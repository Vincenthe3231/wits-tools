//! Throwaway Vault experiment for authenticated random reads and interrupted updates.
//! Run with cargo run --locked --manifest-path src-tauri/Cargo.toml --example vault-storage-prototype.

use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
};

// Each record has its own aligned region. The two commits and each block's two
// copies occupy separate regions so the update can leave the live copy alone.
const BLOCK_BYTES: usize = 4096;
const BLOCKS: usize = 3;
const SLOT_BYTES: u64 = 8192;
const NONCE_BYTES: usize = 24;
const TAG_BYTES: usize = 16;
const COMMIT_BYTES: usize = 8 * (1 + BLOCKS);
type Block = [u8; BLOCK_BYTES];

#[derive(Clone, Copy)]
struct Commit {
    sequence: u64,
    revisions: [u64; BLOCKS],
}

impl Commit {
    // Commit records hold the exact revision to read for each logical block.
    fn encode(self) -> [u8; COMMIT_BYTES] {
        let mut bytes = [0; COMMIT_BYTES];
        for (field, value) in bytes
            .chunks_exact_mut(8)
            .zip(std::iter::once(self.sequence).chain(self.revisions))
        {
            field.copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    fn decode(bytes: [u8; COMMIT_BYTES]) -> Self {
        let field = |index| {
            let start = index * 8;
            u64::from_le_bytes(bytes[start..start + 8].try_into().unwrap())
        };
        Self {
            sequence: field(0),
            revisions: std::array::from_fn(|block| field(block + 1)),
        }
    }
}

// Run the experiment with one writer and a fresh per-container key held in
// memory. This file layout and key handling are for disposable data only.
fn main() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let path = scratch.path().join("vault-storage-prototype.bin");
    let cipher = XChaCha20Poly1305::new(&XChaCha20Poly1305::generate_key(&mut OsRng));
    let initial = Commit {
        sequence: 0,
        revisions: [0; BLOCKS],
    };
    let original = [
        [0x11; BLOCK_BYTES],
        [0x22; BLOCK_BYTES],
        [0x33; BLOCK_BYTES],
    ];
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.set_len(SLOT_BYTES * (2 + 2 * BLOCKS as u64))?;
    for (block, data) in original.iter().enumerate() {
        let offset = block_offset(block, 0);
        write_at(&mut file, offset, &seal(&cipher, offset, 0, data)?)?;
    }
    file.sync_all()?;
    write_at(&mut file, 0, &seal(&cipher, 0, 0, &initial.encode())?)?;
    file.sync_all()?;
    drop(file);

    // The read consults the commit records, then seeks directly to block 1.
    let target = 1;
    check_reopen(&path, &cipher, target, 0, &original[target])?;

    // Prepare an update to the inactive copy. Keep the original commit live
    // until the new block has been flushed and a new commit can be published.
    let updated = [0xA5; BLOCK_BYTES];
    let mut next = initial;
    next.sequence += 1;
    next.revisions[target] += 1;
    let revision = next.revisions[target];
    let data_offset = block_offset(target, revision);
    let data_record = seal(&cipher, data_offset, revision, &updated)?;
    let commit_offset = SLOT_BYTES * (next.sequence % 2);
    let commit_record = seal(&cipher, commit_offset, 0, &next.encode())?;

    // Reopen after each simulated interruption. Flush the partial write to
    // make the fault reproducible without depending on the OS write cache.
    persist(&path, data_offset, &data_record[..data_record.len() / 2])?;
    println!("Simulated interruption during block write.");
    check_reopen(&path, &cipher, target, 0, &original[target])?;

    persist(&path, data_offset, &data_record)?;
    println!("Simulated interruption after flushing data, before publishing the commit.");
    check_reopen(&path, &cipher, target, 0, &original[target])?;

    persist(
        &path,
        commit_offset,
        &commit_record[..commit_record.len() / 2],
    )?;
    println!("Simulated interruption during commit write.");
    check_reopen(&path, &cipher, target, 0, &original[target])?;

    persist(&path, commit_offset, &commit_record)?;
    println!("Published and flushed the complete commit.");
    check_reopen(&path, &cipher, target, 1, &updated)?;
    check_reopen(&path, &cipher, 2, 1, &original[2])?;

    // Once a commit is valid, a corrupt block must fail authentication. The
    // reader must not silently serve the previous revision of that block.
    persist(
        &path,
        data_offset + NONCE_BYTES as u64,
        &[data_record[NONCE_BYTES] ^ 1],
    )?;
    let mut file = File::open(&path)?;
    let commit = load_commit(&mut file, &cipher)?;
    ensure!(commit.sequence == 1, "expected the newest commit");
    ensure!(
        read_block(&mut file, &cipher, commit, target)?.is_none(),
        "corrupt committed block was accepted"
    );
    println!("Rejected the corrupt committed block without falling back to old data.");
    Ok(())
}

// Each logical block alternates between its two slots independently of other
// blocks. Reading a block needs only its revision from the chosen commit.
fn block_offset(block: usize, revision: u64) -> u64 {
    SLOT_BYTES * (2 + 2 * block as u64 + revision % 2)
}

// Bind records to their position and expected revision. Every encryption uses
// a fresh nonce, including if an update is attempted again after interruption.
fn associated_data(offset: u64, revision: u64) -> [u8; 16] {
    let mut bytes = [0; 16];
    bytes[..8].copy_from_slice(&offset.to_le_bytes());
    bytes[8..].copy_from_slice(&revision.to_le_bytes());
    bytes
}

fn seal(cipher: &XChaCha20Poly1305, offset: u64, revision: u64, data: &[u8]) -> Result<Vec<u8>> {
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: data,
                aad: &associated_data(offset, revision),
            },
        )
        .map_err(|_| anyhow::anyhow!("record encryption failed"))?;
    let mut record = nonce.to_vec();
    record.extend_from_slice(&ciphertext);
    Ok(record)
}

// Keep I/O errors distinct from authentication failures. An invalid commit
// candidate is recoverable, while a bad record named by a valid commit is not.
fn read_record<const N: usize>(
    file: &mut File,
    cipher: &XChaCha20Poly1305,
    offset: u64,
    revision: u64,
) -> Result<Option<[u8; N]>> {
    let mut nonce = XNonce::default();
    let mut ciphertext = vec![0; N + TAG_BYTES];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut nonce)?;
    file.read_exact(&mut ciphertext)?;
    Ok(cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &ciphertext,
                aad: &associated_data(offset, revision),
            },
        )
        .ok()
        .and_then(|plaintext| plaintext.try_into().ok()))
}

fn load_commit(file: &mut File, cipher: &XChaCha20Poly1305) -> Result<Commit> {
    let first = read_record(file, cipher, 0, 0)?.map(Commit::decode);
    let second = read_record(file, cipher, SLOT_BYTES, 0)?.map(Commit::decode);
    first
        .into_iter()
        .chain(second)
        .max_by_key(|commit| commit.sequence)
        .context("no authenticated commit")
}

fn read_block(
    file: &mut File,
    cipher: &XChaCha20Poly1305,
    commit: Commit,
    block: usize,
) -> Result<Option<Block>> {
    let revision = commit.revisions[block];
    read_record(file, cipher, block_offset(block, revision), revision)
}

// Open a fresh file handle before each verification so recovery depends only
// on what was published to the scratch file.
fn check_reopen(
    path: &Path,
    cipher: &XChaCha20Poly1305,
    block: usize,
    sequence: u64,
    expected: &Block,
) -> Result<()> {
    let mut file = File::open(path)?;
    let commit = load_commit(&mut file, cipher)?;
    ensure!(commit.sequence == sequence, "unexpected commit sequence");
    let actual =
        read_block(&mut file, cipher, commit, block)?.context("block authentication failed")?;
    ensure!(&actual == expected, "unexpected contents for block {block}");
    let offset = block_offset(block, commit.revisions[block]);
    println!("Verified block {block} at offset {offset} from commit {sequence}.");
    Ok(())
}

fn write_at(file: &mut File, offset: u64, bytes: &[u8]) -> Result<()> {
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(bytes)?;
    Ok(())
}

fn persist(path: &Path, offset: u64, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new().write(true).open(path)?;
    write_at(&mut file, offset, bytes)?;
    file.sync_all()?;
    Ok(())
}
