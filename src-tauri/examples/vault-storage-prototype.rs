//! Throwaway Vault experiment for authenticated random reads and interrupted updates.
//! Run with cargo run --locked --manifest-path src-tauri/Cargo.toml --example vault-storage-prototype.

use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
};

// Keep two independently authenticated records per retained commit in separate
// aligned regions. The two block copies let updates leave live data in place.
const BLOCK_BYTES: usize = 4096;
const BLOCKS: usize = 3;
const SLOT_BYTES: u64 = 8192;
const COMMIT_COPIES: u64 = 2;
const COMMIT_SLOTS: u64 = 2 * COMMIT_COPIES;
const NONCE_BYTES: usize = 24;
const TAG_BYTES: usize = 16;
const COMMIT_BYTES: usize = 8 * (1 + BLOCKS);
type Block = [u8; BLOCK_BYTES];

#[derive(Clone, Copy, PartialEq, Eq)]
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
    // The optional root lets the same workload exercise a mounted test volume.
    let mut arguments = std::env::args_os().skip(1);
    let scratch_root = match arguments.next() {
        None => std::env::temp_dir(),
        Some(flag) if flag == "--scratch-dir" => {
            PathBuf::from(arguments.next().context("--scratch-dir needs a path")?)
        }
        _ => anyhow::bail!("usage: vault-storage-prototype [--scratch-dir PATH]"),
    };
    ensure!(
        arguments.next().is_none(),
        "usage: vault-storage-prototype [--scratch-dir PATH]"
    );
    let scratch = tempfile::Builder::new()
        .prefix("wits-vault-prototype-")
        .tempdir_in(scratch_root)?;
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
    file.set_len(SLOT_BYTES * (COMMIT_SLOTS + 2 * BLOCKS as u64))?;
    for (block, data) in original.iter().enumerate() {
        let offset = block_offset(block, 0);
        write_at(&mut file, offset, &seal(&cipher, offset, 0, data)?)?;
    }
    file.sync_all()?;
    drop(file);
    for offset in commit_offsets(initial.sequence) {
        persist(&path, offset, &seal(&cipher, offset, 0, &initial.encode())?)?;
    }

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
    let [first_offset, second_offset] = commit_offsets(next.sequence);
    let first_record = seal(&cipher, first_offset, 0, &next.encode())?;
    let second_record = seal(&cipher, second_offset, 0, &next.encode())?;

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

    persist(&path, first_offset, &first_record[..first_record.len() / 2])?;
    println!("Simulated interruption during commit write.");
    check_reopen(
        &path,
        &cipher,
        target,
        (0, OpenMode::ReadOnlyRecovery),
        &original[target],
    )?;

    // A verified first copy can survive an interruption before the write is
    // acknowledged. Recovery remains read-only until both copies verify.
    persist(&path, first_offset, &first_record)?;
    println!("Flushed the first commit copy before acknowledging the update.");
    check_reopen(
        &path,
        &cipher,
        target,
        (1, OpenMode::ReadOnlyRecovery),
        &updated,
    )?;
    persist(
        &path,
        second_offset,
        &second_record[..second_record.len() / 2],
    )?;
    println!("Simulated interruption during the second commit copy.");
    check_reopen(
        &path,
        &cipher,
        target,
        (1, OpenMode::ReadOnlyRecovery),
        &updated,
    )?;

    persist(&path, second_offset, &second_record)?;
    println!("Flushed both commit copies and acknowledged the update.");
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

    // Lose either commit copy independently. A surviving verified copy must
    // identify the newest generation even if its partner is entirely erased.
    persist(&path, data_offset, &data_record)?;
    let erased_slot = [0; SLOT_BYTES as usize];
    for (offset, record) in [
        (first_offset, &first_record),
        (second_offset, &second_record),
    ] {
        persist(
            &path,
            offset + NONCE_BYTES as u64,
            &[record[NONCE_BYTES] ^ 1],
        )?;
        check_reopen(
            &path,
            &cipher,
            target,
            (1, OpenMode::ReadOnlyRecovery),
            &updated,
        )?;
        persist(&path, offset, &erased_slot)?;
        check_reopen(
            &path,
            &cipher,
            target,
            (1, OpenMode::ReadOnlyRecovery),
            &updated,
        )?;
        persist(&path, offset, record)?;
    }
    println!("Recovered commit 1 after corruption or erasure of either copy.");

    // Losing both copies removes the prototype's evidence that commit 1 was
    // published. Its leftover data blocks cannot establish publication.
    persist(&path, first_offset, &erased_slot)?;
    persist(&path, second_offset, &erased_slot)?;
    check_reopen(
        &path,
        &cipher,
        target,
        (0, OpenMode::Normal),
        &original[target],
    )?;
    println!("Opened commit 0 after both newer commit copies were erased.");

    println!("Opening the intact older backup.");
    check_reopen(
        &backup,
        &cipher,
        target,
        (0, OpenMode::Normal),
        &original[target],
    )?;
    println!("All Vault storage prototype checks passed.");
    Ok(())
}

// Alternate commit generations between pairs while binding each copy to its
// physical location through the existing authenticated record encoding.
fn commit_offsets(sequence: u64) -> [u64; 2] {
    let first = SLOT_BYTES * COMMIT_COPIES * (sequence % 2);
    [first, first + SLOT_BYTES]
}

// Each logical block alternates between its two slots independently of other
// blocks. Reading a block needs only its revision from the chosen commit.
fn block_offset(block: usize, revision: u64) -> u64 {
    SLOT_BYTES * (COMMIT_SLOTS + 2 * block as u64 + revision % 2)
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

// Select the newest authenticated generation. A degraded pair keeps the open
// read-only because its missing or damaged bytes may hide a newer state.
fn load_commit(file: &mut File, cipher: &XChaCha20Poly1305) -> Result<(Commit, OpenMode)> {
    let (first, first_degraded) = read_commit_pair(file, cipher, 0)?;
    let (second, second_degraded) = read_commit_pair(file, cipher, 1)?;
    let latest = first
        .into_iter()
        .chain(second)
        .max_by_key(|commit| commit.sequence)
        .context("no authenticated commit")?;
    let mode = if first_degraded || second_degraded {
        OpenMode::ReadOnlyRecovery
    } else {
        OpenMode::Normal
    };
    Ok((latest, mode))
}

// A valid record's authenticated mapping is sufficient for read-only recovery.
// If both copies verify but disagree, only distinct generations can be ranked.
fn read_commit_pair(
    file: &mut File,
    cipher: &XChaCha20Poly1305,
    pair: u64,
) -> Result<(Option<Commit>, bool)> {
    let [first_offset, second_offset] = commit_offsets(pair);
    let first = read_record(file, cipher, first_offset, 0)?;
    let second = read_record(file, cipher, second_offset, 0)?;
    match (first, second) {
        (Record::Verified(first), Record::Verified(second)) => {
            let first = Commit::decode(first);
            let second = Commit::decode(second);
            if first == second {
                return Ok((Some(first), false));
            }
            ensure!(
                first.sequence != second.sequence,
                "conflicting authenticated commit copies"
            );
            let latest = if first.sequence > second.sequence {
                first
            } else {
                second
            };
            Ok((Some(latest), true))
        }
        (Record::Verified(bytes), _) | (_, Record::Verified(bytes)) => {
            Ok((Some(Commit::decode(bytes)), true))
        }
        (Record::Empty, Record::Empty) => Ok((None, false)),
        _ => Ok((None, true)),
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
            "Read-only recovery. Commit evidence is incomplete or damaged. Data may be from an earlier state."
        );
    }
    let actual =
        read_block(&mut file, cipher, commit, block)?.context("block authentication failed")?;
    ensure!(&actual == expected, "unexpected contents for block {block}");
    let offset = block_offset(block, commit.revisions[block]);
    println!("Verified block {block} at offset {offset} from commit {sequence}.");

    // Test the actual recovery handle after decrypting a block. Write back the
    // existing first byte so a regression cannot change the fixture contents.
    if mode == OpenMode::ReadOnlyRecovery {
        let mut first_byte = [0];
        file.rewind()?;
        file.read_exact(&mut first_byte)?;
        file.rewind()?;
        ensure!(
            file.write_all(&first_byte)
                .is_err_and(|error| error.kind() == ErrorKind::PermissionDenied),
            "expected the recovery handle to deny writes"
        );
        println!("Recovery decrypted the verified block and denied writing to the container.");
    }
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
