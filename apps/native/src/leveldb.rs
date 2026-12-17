// <wtl> project: orca | file: apps/native/src/leveldb.rs | author: watchthelight </wtl>
//! A reader for the files of a LevelDB folder, for one purpose: the page of Orca 2.5.6 kept its
//! settings in the WebView's Local Storage, which Chromium keeps in LevelDB, and `carry.rs`
//! needs those few values once (docs/plans/native-app-2.6.md, risk 3).
//!
//! It reads and never writes. It understands the two kinds of file that hold data, from the
//! documented formats (leveldb's `doc/log_format.md` and `doc/table_format.md`): the write-ahead
//! log (`*.log`) and the sorted table (`*.ldb`, and `*.sst` as older versions named it), with
//! Snappy blocks. It does not read the MANIFEST: every file in the folder is read, and for each
//! key the entry with the highest sequence number wins, which is what the database itself
//! resolves to (a file that compaction left behind holds older entries only). A folder that
//! another program has open, a file that is cut short and a block whose checksum is wrong are
//! reported in [`Scan`] and never stop the rest from being read.
//!
//! A table block compressed with anything but Snappy (Zstandard is the other one Chromium's
//! LevelDB can write) is reported as damaged: no dependency was added for it.

use std::collections::BTreeMap;
use std::path::Path;

/// The size of a log block.
const BLOCK: usize = 32768;
/// The bytes at the end of a table: two block handles, padding, and the magic number.
const FOOTER: usize = 48;
/// The magic number that ends every table, as it is written (little endian).
const MAGIC: u64 = 0xdb47_7524_8b80_fb57;
/// The biggest file read. A Local Storage database of this program's page is a few kilobytes;
/// a folder with a file over this is not what was looked for.
const LARGEST_FILE: u64 = 64 * 1024 * 1024;
/// The biggest block a table may hold when decompressed (leveldb writes blocks of 4 KiB).
const LARGEST_BLOCK: usize = 16 * 1024 * 1024;

/// What was read of a folder.
#[derive(Debug, Default)]
pub struct Scan {
    /// The value each wanted key has now, or `None` where the newest entry is a deletion.
    pub newest: BTreeMap<Vec<u8>, (u64, Option<Vec<u8>>)>,
    /// How many files the folder holds that this reader looks at.
    pub files: usize,
    /// A file could not be opened or read: another program may hold it. Worth trying again.
    pub busy: bool,
    /// A file or part of one was cut short, failed its checksum or is in a form not understood.
    /// What came before it was still read.
    pub damaged: bool,
}

impl Scan {
    fn put(&mut self, key: &[u8], seq: u64, value: Option<&[u8]>) {
        match self.newest.get(key) {
            Some((was, _)) if *was >= seq => {}
            _ => {
                self.newest.insert(key.to_vec(), (seq, value.map(<[u8]>::to_vec)));
            }
        }
    }
}

/// Reads every log and table in `folder`, keeping the entries whose user key `wanted` accepts.
/// A folder that is not there gives `None`.
pub fn scan(folder: &Path, wanted: &dyn Fn(&[u8]) -> bool) -> Option<Scan> {
    let listing = std::fs::read_dir(folder).ok()?;
    let mut out = Scan::default();
    let mut names: Vec<_> = listing
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .collect();
    // Oldest first, so that the order is the database's own; the sequence numbers decide anyway.
    names.sort();
    for path in names {
        let kind = match path.extension().and_then(|ext| ext.to_str()) {
            Some("log") => Kind::Log,
            Some("ldb" | "sst") => Kind::Table,
            _ => continue,
        };
        out.files += 1;
        let too_big = std::fs::metadata(&path).map(|meta| meta.len() > LARGEST_FILE);
        let bytes = match too_big {
            Ok(false) => std::fs::read(&path),
            Ok(true) => {
                out.damaged = true;
                continue;
            }
            Err(error) => Err(error),
        };
        let Ok(bytes) = bytes else {
            out.busy = true;
            continue;
        };
        let whole = match kind {
            Kind::Log => read_log(&bytes, wanted, &mut out),
            Kind::Table => read_table(&bytes, wanted, &mut out),
        };
        if !whole {
            out.damaged = true;
        }
    }
    Some(out)
}

#[derive(Clone, Copy)]
enum Kind {
    Log,
    Table,
}

/// The checksum leveldb keeps in its files: CRC-32C, in the form it is stored (rotated and
/// offset, so that a checksum of data holding a checksum is not trivial).
pub fn masked_crc(data: &[u8]) -> u32 {
    let crc = crc32c(data);
    crc.rotate_right(15).wrapping_add(0xa282_ead8)
}

fn crc32c(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0x82f6_3b78 & (!(crc & 1)).wrapping_add(1));
        }
    }
    !crc
}

/// A variable-length integer of at most 64 bits, and the bytes after it.
fn varint(bytes: &[u8]) -> Option<(u64, &[u8])> {
    let mut value = 0u64;
    for (at, byte) in bytes.iter().enumerate().take(10) {
        value |= u64::from(byte & 0x7f).checked_shl(7 * at as u32)?;
        if byte & 0x80 == 0 {
            return Some((value, &bytes[at + 1..]));
        }
    }
    None
}

fn le32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))
}

fn le64(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?))
}

// The write-ahead log.

/// Whether the log was read to its end.
fn read_log(bytes: &[u8], wanted: &dyn Fn(&[u8]) -> bool, out: &mut Scan) -> bool {
    let mut whole = true;
    let mut record: Vec<u8> = Vec::new();
    let mut open = false;
    'blocks: for block in bytes.chunks(BLOCK) {
        let mut rest = block;
        while rest.len() >= 7 {
            let (head, after) = rest.split_at(7);
            let (Some(stored), Some(length)) = (le32(head), head.get(4..6)) else {
                whole = false;
                break 'blocks;
            };
            let length = usize::from(u16::from_le_bytes([length[0], length[1]]));
            let kind = head[6];
            let Some(data) = after.get(..length) else {
                // A record cut short is the tail a crash leaves.
                whole = false;
                break 'blocks;
            };
            if kind == 0 && length == 0 {
                // Zeroes: the rest of a block that was preallocated.
                break;
            }
            let mut sum = vec![kind];
            sum.extend_from_slice(data);
            if masked_crc(&sum) != stored {
                whole = false;
                break 'blocks;
            }
            rest = &after[length..];
            match kind {
                1 => {
                    batch(data, wanted, out);
                    record.clear();
                    open = false;
                }
                2 => {
                    record.clear();
                    record.extend_from_slice(data);
                    open = true;
                }
                3 if open => record.extend_from_slice(data),
                4 if open => {
                    record.extend_from_slice(data);
                    batch(&record, wanted, out);
                    record.clear();
                    open = false;
                }
                _ => {
                    whole = false;
                    break 'blocks;
                }
            }
        }
    }
    whole && !open
}

/// One write batch: the sequence number of its first entry, how many there are, then each as a
/// tag (1 a value, 0 a deletion), a key and for a value the value.
fn batch(mut bytes: &[u8], wanted: &dyn Fn(&[u8]) -> bool, out: &mut Scan) {
    let (Some(first), Some(count)) = (le64(bytes), bytes.get(8..).and_then(le32)) else {
        out.damaged = true;
        return;
    };
    bytes = bytes.get(12..).unwrap_or_default();
    for n in 0..u64::from(count) {
        let Some((&tag, after)) = bytes.split_first() else {
            out.damaged = true;
            return;
        };
        let Some((key, after)) = sized(after) else {
            out.damaged = true;
            return;
        };
        let (value, after) = if tag == 1 {
            match sized(after) {
                Some((value, after)) => (Some(value), after),
                None => {
                    out.damaged = true;
                    return;
                }
            }
        } else {
            (None, after)
        };
        bytes = after;
        if wanted(key) {
            out.put(key, first.saturating_add(n), value);
        }
    }
}

/// A length and that many bytes, and what follows.
fn sized(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = varint(bytes)?;
    let length = usize::try_from(length).ok()?;
    Some((rest.get(..length)?, rest.get(length..)?))
}

// The sorted table.

/// Whether the table was read to its end.
fn read_table(bytes: &[u8], wanted: &dyn Fn(&[u8]) -> bool, out: &mut Scan) -> bool {
    let Some(footer) = bytes.len().checked_sub(FOOTER).and_then(|at| bytes.get(at..)) else {
        return false;
    };
    if le64(&footer[FOOTER - 8..]) != Some(MAGIC) {
        return false;
    }
    // The footer holds the handle of the metaindex block, then that of the index block.
    let Some((_, after_meta)) = handle(footer) else { return false };
    let Some((index, _)) = handle(after_meta) else { return false };
    let Some(index) = block(bytes, index) else { return false };
    let Some(entries) = entries(&index) else { return false };
    let mut whole = true;
    for (_, value) in entries {
        let Some((place, _)) = handle(&value) else {
            whole = false;
            continue;
        };
        let Some(data) = block(bytes, place) else {
            whole = false;
            continue;
        };
        let Some(rows) = entries_of(&data) else {
            whole = false;
            continue;
        };
        for (key, value) in rows {
            // An internal key is the user key and eight bytes: the sequence number shifted
            // left by eight, with the kind of entry (1 a value, 0 a deletion) below it.
            let Some(split) = key.len().checked_sub(8) else {
                whole = false;
                continue;
            };
            let user = &key[..split];
            let Some(trailer) = le64(&key[split..]) else { continue };
            if wanted(user) {
                let live = trailer & 0xff == 1;
                out.put(user, trailer >> 8, live.then_some(value.as_slice()));
            }
        }
    }
    whole
}

/// A block handle: where a block starts in the file and how long it is without its trailer.
type Place = (usize, usize);

fn handle(bytes: &[u8]) -> Option<(Place, &[u8])> {
    let (offset, rest) = varint(bytes)?;
    let (size, rest) = varint(rest)?;
    Some(((usize::try_from(offset).ok()?, usize::try_from(size).ok()?), rest))
}

/// The contents of the block at `place`, checked and decompressed. Its trailer is one byte of
/// compression and four of checksum, over the contents and that byte.
fn block(bytes: &[u8], (offset, size): Place) -> Option<Vec<u8>> {
    let end = offset.checked_add(size)?;
    let stored = bytes.get(offset..end.checked_add(5)?)?;
    let (contents, trailer) = stored.split_at(size);
    if masked_crc(stored.get(..size + 1)?) != le32(&trailer[1..])? {
        return None;
    }
    match trailer[0] {
        0 => Some(contents.to_vec()),
        1 => snappy(contents),
        _ => None,
    }
}

/// The rows of an index block, in the form of a block (see [`entries_of`]).
fn entries(block: &[u8]) -> Option<Vec<(Vec<u8>, Vec<u8>)>> {
    entries_of(block)
}

/// The rows of a block: keys that share their start with the key before them, then the restart
/// points and how many there are.
fn entries_of(block: &[u8]) -> Option<Vec<(Vec<u8>, Vec<u8>)>> {
    let restarts = usize::try_from(le32(block.get(block.len().checked_sub(4)?..)?)?).ok()?;
    let end = block.len().checked_sub(4)?.checked_sub(restarts.checked_mul(4)?)?;
    let mut rest = block.get(..end)?;
    let mut rows = Vec::new();
    let mut key: Vec<u8> = Vec::new();
    while !rest.is_empty() {
        let (shared, after) = varint(rest)?;
        let (fresh, after) = varint(after)?;
        let (length, after) = varint(after)?;
        let (shared, fresh, length) = (
            usize::try_from(shared).ok()?,
            usize::try_from(fresh).ok()?,
            usize::try_from(length).ok()?,
        );
        key.truncate(shared.min(key.len()));
        if shared > key.len() {
            return None;
        }
        key.extend_from_slice(after.get(..fresh)?);
        let value = after.get(fresh..fresh.checked_add(length)?)?;
        rows.push((key.clone(), value.to_vec()));
        rest = after.get(fresh + length..)?;
    }
    Some(rows)
}

/// Snappy's block format: the length it expands to, then literals and copies.
pub fn snappy(bytes: &[u8]) -> Option<Vec<u8>> {
    let (length, mut rest) = varint(bytes)?;
    let length = usize::try_from(length).ok().filter(|length| *length <= LARGEST_BLOCK)?;
    let mut out: Vec<u8> = Vec::with_capacity(length);
    while let Some((&tag, after)) = rest.split_first() {
        rest = after;
        match tag & 3 {
            0 => {
                let mut count = usize::from(tag >> 2);
                if count >= 60 {
                    let extra = count - 59;
                    let size = rest.get(..extra)?;
                    count = size.iter().rev().fold(0usize, |all, b| (all << 8) | usize::from(*b));
                    rest = rest.get(extra..)?;
                }
                let count = count.checked_add(1)?;
                out.extend_from_slice(rest.get(..count)?);
                rest = rest.get(count..)?;
            }
            kind => {
                let (count, back) = match kind {
                    1 => {
                        let low = usize::from(*rest.first()?);
                        rest = rest.get(1..)?;
                        (4 + usize::from((tag >> 2) & 7), (usize::from(tag >> 5) << 8) | low)
                    }
                    2 => {
                        let back = usize::from(u16::from_le_bytes([*rest.first()?, *rest.get(1)?]));
                        rest = rest.get(2..)?;
                        (1 + usize::from(tag >> 2), back)
                    }
                    _ => {
                        let back = usize::try_from(le32(rest)?).ok()?;
                        rest = rest.get(4..)?;
                        (1 + usize::from(tag >> 2), back)
                    }
                };
                if back == 0 || back > out.len() {
                    return None;
                }
                // A copy may overlap what it writes, so it goes one byte at a time.
                for _ in 0..count {
                    out.push(out[out.len() - back]);
                }
            }
        }
        if out.len() > length {
            return None;
        }
    }
    (out.len() == length).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::{crc32c, masked_crc, snappy, varint};

    #[test]
    fn crc32c_matches_the_published_check_value() {
        assert_eq!(crc32c(b"123456789"), 0xe306_9283);
        assert_eq!(crc32c(&[0u8; 32]), 0x8a91_36aa);
        assert_ne!(masked_crc(b"a"), crc32c(b"a"));
    }

    #[test]
    fn varints_read_one_to_ten_bytes() {
        assert_eq!(varint(&[0x05, 9]), Some((5, &[9u8][..])));
        assert_eq!(varint(&[0xac, 0x02]), Some((300, &[][..])));
        assert_eq!(varint(&[0x80]), None);
        assert_eq!(varint(&[]), None);
    }

    #[test]
    fn snappy_reads_literals_and_overlapping_copies() {
        // "abcabcabcabc": a literal of three, then a copy of nine from three back.
        let packed = [12, 0x08, b'a', b'b', b'c', 0x01 | (5 << 2), 3];
        assert_eq!(snappy(&packed).as_deref(), Some(&b"abcabcabcabc"[..]));
        // A length that does not match, an offset before the start and a cut-off literal.
        assert_eq!(snappy(&[13, 0x08, b'a', b'b', b'c']), None);
        assert_eq!(snappy(&[4, 0x00, b'a', 0x01, 9]), None);
        assert_eq!(snappy(&[5, 0x10, b'a']), None);
    }
}
