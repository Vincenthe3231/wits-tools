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

// Empty slots are expected in a freshly created container. A populated slot
// that fails authentication is evidence that a commit record may be damaged.
enum Record<T> {
    Empty,
    Invalid,
    Verified(T),
}

#[derive(Debug, PartialEq, Eq)]
enum OpenMode {
    Normal,
    ReadOnlyRecovery,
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

    // Keep a complete older copy to distinguish normal backup use from recovery
    // inside a container that has a damaged commit record.
    let backup = scratch.path().join("intact-older-backup.bin");
    std::fs::copy(&path, &backup)?;

    // The read consults the commit records, then seeks directly to block 1.
    let target = 1;
    check_reopen(
        &path,
        &cipher,
        target,
        (0, OpenMode::Normal),
        &original[target],
    )?;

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
    check_reopen(
        &path,
        &cipher,
        target,
        (0, OpenMode::Normal),
        &original[target],
    )?;

    persist(&path, data_offset, &data_record)?;
    println!("Simulated interruption after flushing data, before publishing the commit.");
    check_reopen(
        &path,
        &cipher,
        target,
        (0, OpenMode::Normal),
        &original[target],
    )?;

    persist(
        &path,
        commit_offset,
        &commit_record[..commit_record.len() / 2],
    )?;
    println!("Simulated interruption during commit write.");
    check_reopen(
        &path,
        &cipher,
        target,
        (0, OpenMode::ReadOnlyRecovery),
        &original[target],
    )?;

    persist(&path, commit_offset, &commit_record)?;
    println!("Published and flushed the complete commit.");
    check_reopen(&path, &cipher, target, (1, OpenMode::Normal), &updated)?;
    check_reopen(&path, &cipher, 2, (1, OpenMode::Normal), &original[2])?;

    // Once a commit is valid, a corrupt block must fail authentication. The
    // reader must not silently serve the previous revision of that block.
    persist(
        &path,
        data_offset + NONCE_BYTES as u64,
        &[data_record[NONCE_BYTES] ^ 1],
    )?;
    let mut file = File::open(&path)?;
    let (commit, mode) = load_commit(&mut file, &cipher)?;
    ensure!(
        commit.sequence == 1 && mode == OpenMode::Normal,
        "expected the latest verified commit"
    );
    ensure!(
        read_block(&mut file, &cipher, commit, target)?.is_none(),
        "corrupt committed block was accepted"
    );
    println!("Rejected the corrupt committed block without falling back to old data.");
    drop(file);

    // Restore the data block and damage only the published commit. Its bytes
    // cannot establish whether the damage happened during or after publication.
    persist(&path, data_offset, &data_record)?;
    persist(
        &path,
        commit_offset + NONCE_BYTES as u64,
        &[commit_record[NONCE_BYTES] ^ 1],
    )?;
    println!("Damaged the commit record after verifying the published update.");
    check_reopen(
        &path,
        &cipher,
        target,
        (0, OpenMode::ReadOnlyRecovery),
        &original[target],
    )?;

    // Restore and verify the complete commit before erasing its entire slot.
    // A zeroed slot looks unused to this prototype, even after a valid commit.
    persist(&path, commit_offset, &commit_record)?;
    check_reopen(&path, &cipher, target, (1, OpenMode::Normal), &updated)?;
    persist(&path, commit_offset, &[0; SLOT_BYTES as usize])?;
    println!("Erased the entire slot for the verified commit 1.");
    check_reopen(
        &path,
        &cipher,
        target,
        (0, OpenMode::Normal),
        &original[target],
    )?;
    println!("Observed a normal open with commit 0 after complete slot erasure.");

    println!("Opening the intact older backup.");
    check_reopen(
        &backup,
        &cipher,
        target,
        (0, OpenMode::Normal),
        &original[target],
    )?;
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

// An all-zero record is an unused slot in this prototype. Preserve I/O errors
// so unreadable storage cannot be classified as an authentication failure.
fn read_record<const N: usize>(
    file: &mut File,
    cipher: &XChaCha20Poly1305,
    offset: u64,
    revision: u64,
) -> Result<Record<[u8; N]>> {
    let mut nonce = XNonce::default();
    let mut ciphertext = vec![0; N + TAG_BYTES];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut nonce)?;
    file.read_exact(&mut ciphertext)?;
    if nonce.iter().chain(&ciphertext).all(|&byte| byte == 0) {
        return Ok(Record::Empty);
    }
    Ok(cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &ciphertext,
                aad: &associated_data(offset, revision),
            },
        )
        .ok()
        .and_then(|plaintext| plaintext.try_into().ok())
        .map_or(Record::Invalid, Record::Verified))
}

// Only authenticated commits have a trustworthy sequence. If the other slot
// is damaged, offer the verified commit for read-only recovery regardless of
// which commit may have occupied the damaged slot.
fn load_commit(file: &mut File, cipher: &XChaCha20Poly1305) -> Result<(Commit, OpenMode)> {
    let first = read_record(file, cipher, 0, 0)?;
    let second = read_record(file, cipher, SLOT_BYTES, 0)?;
    match (first, second) {
        (Record::Verified(first), Record::Verified(second)) => {
            let first = Commit::decode(first);
            let second = Commit::decode(second);
            let latest = if first.sequence > second.sequence {
                first
            } else {
                second
            };
            Ok((latest, OpenMode::Normal))
        }
        (Record::Verified(bytes), Record::Empty) | (Record::Empty, Record::Verified(bytes)) => {
            Ok((Commit::decode(bytes), OpenMode::Normal))
        }
        (Record::Verified(bytes), Record::Invalid) | (Record::Invalid, Record::Verified(bytes)) => {
            Ok((Commit::decode(bytes), OpenMode::ReadOnlyRecovery))
        }
        _ => anyhow::bail!("no authenticated commit"),
    }
}

// Read only the revision named by the verified commit. A bad selected record
// must fail the read even if an older copy of the block is still on disk.
fn read_block(
    file: &mut File,
    cipher: &XChaCha20Poly1305,
    commit: Commit,
    block: usize,
) -> Result<Option<Block>> {
    let revision = commit.revisions[block];
    match read_record(file, cipher, block_offset(block, revision), revision)? {
        Record::Verified(block) => Ok(Some(block)),
        Record::Empty | Record::Invalid => Ok(None),
    }
}

// Open a fresh file handle before each verification so recovery depends only
// on what was published to the scratch file.
fn check_reopen(
    path: &Path,
    cipher: &XChaCha20Poly1305,
    block: usize,
    expected_open: (u64, OpenMode),
    expected: &Block,
) -> Result<()> {
    let mut file = File::open(path)?;
    let (commit, mode) = load_commit(&mut file, cipher)?;
    let (sequence, expected_mode) = expected_open;
    ensure!(commit.sequence == sequence, "unexpected commit sequence");
    ensure!(mode == expected_mode, "unexpected open mode: {mode:?}");
    if mode == OpenMode::ReadOnlyRecovery {
        println!(
            "Read-only recovery. A commit record is damaged. Data may be from an earlier state."
        );
    }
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
