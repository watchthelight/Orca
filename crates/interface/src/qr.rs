// <wtl> project: orca | file: crates/interface/src/qr.rs | author: watchthelight </wtl>
//! The QR code of the phone panel (pod/WebControl.svelte), drawn from the room's address.
//!
//! 2.5.6's page makes it with the npm package `qrcode-generator` 2.0.4 (`qrcode(0, "M")`: the
//! smallest version that holds the text, error correction level M, byte mode) and draws one
//! square for each dark module on white. This is that package's encoder in Rust, step for
//! step, so that the same text gives the same modules, mask included (the package chooses
//! its mask by its own penalty scores, which differ a little from the standard's;
//! `tests/qr.rs` holds the output of the package for four texts).
//!
//! The encoder is a port of `qrcode-generator` by Kazuhiko Arase, which is under the MIT
//! license:
//!
//! Copyright (c) 2009 Kazuhiko Arase. Permission is hereby granted, free of charge, to any
//! person obtaining a copy of this software and associated documentation files (the
//! "Software"), to deal in the Software without restriction, including without limitation the
//! rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
//! the Software, and to permit persons to whom the Software is furnished to do so, subject to
//! the following conditions: the above copyright notice and this permission notice shall be
//! included in all copies or substantial portions of the Software. The Software is provided
//! "as is", without warranty of any kind.
//!
//! Only level M is built, since that is the only one the page asks for.

// The loops and the mask rules stay as the package writes them, so that each can be read
// against it.
#![allow(clippy::needless_range_loop, clippy::manual_is_multiple_of)]

/// The side margin of the picture, in the units of its view box (`margin: 2`).
pub const MARGIN: f32 = 2.0;
/// The side of one module, in the same units (`cellSize: 6`).
pub const CELL: f32 = 6.0;

/// Where the alignment patterns stand, for each version from 1 to 40.
const POSITIONS: [&[usize]; 40] = [
    &[],
    &[6, 18],
    &[6, 22],
    &[6, 26],
    &[6, 30],
    &[6, 34],
    &[6, 22, 38],
    &[6, 24, 42],
    &[6, 26, 46],
    &[6, 28, 50],
    &[6, 30, 54],
    &[6, 32, 58],
    &[6, 34, 62],
    &[6, 26, 46, 66],
    &[6, 26, 48, 70],
    &[6, 26, 50, 74],
    &[6, 30, 54, 78],
    &[6, 30, 56, 82],
    &[6, 30, 58, 86],
    &[6, 34, 62, 90],
    &[6, 28, 50, 72, 94],
    &[6, 26, 50, 74, 98],
    &[6, 30, 54, 78, 102],
    &[6, 28, 54, 80, 106],
    &[6, 32, 58, 84, 110],
    &[6, 30, 58, 86, 114],
    &[6, 34, 62, 90, 118],
    &[6, 26, 50, 74, 98, 122],
    &[6, 30, 54, 78, 102, 126],
    &[6, 26, 52, 78, 104, 130],
    &[6, 30, 56, 82, 108, 134],
    &[6, 34, 60, 86, 112, 138],
    &[6, 30, 58, 86, 114, 142],
    &[6, 34, 62, 90, 118, 146],
    &[6, 30, 54, 78, 102, 126, 150],
    &[6, 24, 50, 76, 102, 128, 154],
    &[6, 28, 54, 80, 106, 132, 158],
    &[6, 32, 58, 84, 110, 136, 162],
    &[6, 26, 54, 82, 110, 138, 166],
    &[6, 30, 58, 86, 114, 142, 170],
];

/// How the data of each version is cut into blocks at level M: `[count, total, data]` groups.
const BLOCKS_M: [&[usize]; 40] = [
    &[1, 26, 16],
    &[1, 44, 28],
    &[1, 70, 44],
    &[2, 50, 32],
    &[2, 67, 43],
    &[4, 43, 27],
    &[4, 49, 31],
    &[2, 60, 38, 2, 61, 39],
    &[3, 58, 36, 2, 59, 37],
    &[4, 69, 43, 1, 70, 44],
    &[1, 80, 50, 4, 81, 51],
    &[6, 58, 36, 2, 59, 37],
    &[8, 59, 37, 1, 60, 38],
    &[4, 64, 40, 5, 65, 41],
    &[5, 65, 41, 5, 66, 42],
    &[7, 73, 45, 3, 74, 46],
    &[10, 74, 46, 1, 75, 47],
    &[9, 69, 43, 4, 70, 44],
    &[3, 70, 44, 11, 71, 45],
    &[3, 67, 41, 13, 68, 42],
    &[17, 68, 42],
    &[17, 74, 46],
    &[4, 75, 47, 14, 76, 48],
    &[6, 73, 45, 14, 74, 46],
    &[8, 75, 47, 13, 76, 48],
    &[19, 74, 46, 4, 75, 47],
    &[22, 73, 45, 3, 74, 46],
    &[3, 73, 45, 23, 74, 46],
    &[21, 73, 45, 7, 74, 46],
    &[19, 75, 47, 10, 76, 48],
    &[2, 74, 46, 29, 75, 47],
    &[10, 74, 46, 23, 75, 47],
    &[14, 74, 46, 21, 75, 47],
    &[14, 74, 46, 23, 75, 47],
    &[12, 75, 47, 26, 76, 48],
    &[6, 75, 47, 34, 76, 48],
    &[29, 74, 46, 14, 75, 47],
    &[13, 74, 46, 32, 75, 47],
    &[40, 75, 47, 7, 76, 48],
    &[18, 75, 47, 31, 76, 48],
];

/// A QR code: which of its modules are dark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qr {
    count: usize,
    dark: Vec<bool>,
}

impl Qr {
    /// The code for `text`, in the smallest version that holds it, or `None` when it is too
    /// long for version 40.
    pub fn new(text: &str) -> Option<Self> {
        // The package turns each UTF-16 unit into one byte: the low eight bits.
        let bytes: Vec<u8> = text.encode_utf16().map(|unit| (unit & 0xff) as u8).collect();
        let version = (1..=40).find(|version| fits(&bytes, *version))?;
        let data = make_data(&bytes, version);
        let mut pattern = 0;
        let mut lowest = f64::MAX;
        for mask in 0..8 {
            let modules = place(version, &data, mask, true);
            let lost = lost_points(&modules);
            if mask == 0 || lowest > lost {
                lowest = lost;
                pattern = mask;
            }
        }
        let modules = place(version, &data, pattern, false);
        let count = modules.len();
        let dark = modules.into_iter().flatten().map(|module| module == Some(true)).collect();
        Some(Self { count, dark })
    }

    /// Modules along one side.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Whether the module at `row`, `column` is dark.
    pub fn is_dark(&self, row: usize, column: usize) -> bool {
        row < self.count && column < self.count && self.dark[row * self.count + column]
    }

    /// The side of the picture in its own units: the modules at their size and a margin each
    /// side (`createSvgTag`: `count * cellSize + margin * 2`).
    pub fn size(&self) -> f32 {
        self.count as f32 * CELL + MARGIN * 2.0
    }
}

/// The blocks of a version at level M, as the package lists them: `(total, data)` for each.
fn blocks(version: usize) -> Vec<(usize, usize)> {
    let row = BLOCKS_M[version - 1];
    let mut out = Vec::new();
    for group in row.chunks(3) {
        for _ in 0..group[0] {
            out.push((group[1], group[2]));
        }
    }
    out
}

/// How many bits the length of a byte-mode text takes in a version.
fn length_bits(version: usize) -> usize {
    if version < 10 { 8 } else { 16 }
}

/// Whether the text fits in the version.
fn fits(bytes: &[u8], version: usize) -> bool {
    let room: usize = blocks(version).iter().map(|(_, data)| data).sum();
    4 + length_bits(version) + 8 * bytes.len() <= room * 8
}

/// The bits put one after the other.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    length: usize,
}

impl Bits {
    fn bit(&mut self, on: bool) {
        if self.bytes.len() <= self.length / 8 {
            self.bytes.push(0);
        }
        if on {
            self.bytes[self.length / 8] |= 0x80 >> (self.length % 8);
        }
        self.length += 1;
    }

    fn put(&mut self, number: u32, length: usize) {
        for at in 0..length {
            self.bit((number >> (length - at - 1)) & 1 == 1);
        }
    }
}

/// The data and the error correction of each block, put together in the order they are
/// written (`createData`, `createBytes`).
fn make_data(text: &[u8], version: usize) -> Vec<u8> {
    let blocks = blocks(version);
    let mut buffer = Bits::default();
    buffer.put(4, 4);
    buffer.put(text.len() as u32, length_bits(version));
    for byte in text {
        buffer.put(u32::from(*byte), 8);
    }
    let total: usize = blocks.iter().map(|(_, data)| data).sum();
    if buffer.length + 4 <= total * 8 {
        buffer.put(0, 4);
    }
    while buffer.length % 8 != 0 {
        buffer.bit(false);
    }
    loop {
        if buffer.length >= total * 8 {
            break;
        }
        buffer.put(0xec, 8);
        if buffer.length >= total * 8 {
            break;
        }
        buffer.put(0x11, 8);
    }

    let mut offset = 0;
    let mut data_blocks: Vec<Vec<u8>> = Vec::new();
    let mut error_blocks: Vec<Vec<u8>> = Vec::new();
    for (all, data) in &blocks {
        let words = buffer.bytes[offset..offset + data].to_vec();
        offset += data;
        let divisor = generator(all - data);
        let raw = polynomial(&words, divisor.len() - 1);
        let rest = modulo(&raw, &divisor);
        let wanted = divisor.len() - 1;
        let errors = (0..wanted)
            .map(|at| {
                let place = at as isize + rest.len() as isize - wanted as isize;
                if place >= 0 { rest[place as usize] } else { 0 }
            })
            .collect();
        data_blocks.push(words);
        error_blocks.push(errors);
    }
    let longest_data = data_blocks.iter().map(Vec::len).max().unwrap_or(0);
    let longest_error = error_blocks.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = Vec::new();
    for at in 0..longest_data {
        for block in &data_blocks {
            if at < block.len() {
                out.push(block[at]);
            }
        }
    }
    for at in 0..longest_error {
        for block in &error_blocks {
            if at < block.len() {
                out.push(block[at]);
            }
        }
    }
    out
}

// Arithmetic over GF(256), for the error correction words.

fn tables() -> ([u8; 256], [u8; 256]) {
    let mut exp = [0u8; 256];
    let mut log = [0u8; 256];
    for at in 0..8 {
        exp[at] = 1 << at;
    }
    for at in 8..256 {
        exp[at] = exp[at - 4] ^ exp[at - 5] ^ exp[at - 6] ^ exp[at - 8];
    }
    for at in 0..255 {
        log[usize::from(exp[at])] = at as u8;
    }
    (exp, log)
}

fn gexp(n: i32) -> u8 {
    let mut n = n;
    while n < 0 {
        n += 255;
    }
    while n >= 256 {
        n -= 255;
    }
    tables().0[n as usize]
}

fn glog(n: u8) -> i32 {
    i32::from(tables().1[usize::from(n)])
}

/// A polynomial from its coefficients, leading zeros dropped and `shift` zeros added.
fn polynomial(numbers: &[u8], shift: usize) -> Vec<u8> {
    let lead = numbers.iter().take_while(|n| **n == 0).count();
    let mut out = numbers[lead..].to_vec();
    out.resize(out.len() + shift, 0);
    out
}

fn multiply(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            out[i + j] ^= gexp(glog(*x) + glog(*y));
        }
    }
    polynomial(&out, 0)
}

fn modulo(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut current = a.to_vec();
    while current.len() >= b.len() {
        let ratio = glog(current[0]) - glog(b[0]);
        for (at, divisor) in b.iter().enumerate() {
            current[at] ^= gexp(glog(*divisor) + ratio);
        }
        current = polynomial(&current, 0);
    }
    current
}

/// The generator polynomial for this many error correction words.
fn generator(words: usize) -> Vec<u8> {
    let mut a = vec![1u8];
    for at in 0..words {
        a = multiply(&a, &[1, gexp(at as i32)]);
    }
    a
}

// The grid.

type Grid = Vec<Vec<Option<bool>>>;

fn probe(modules: &mut Grid, row: usize, column: usize) {
    let count = modules.len() as isize;
    for r in -1isize..=7 {
        let y = row as isize + r;
        if y <= -1 || count <= y {
            continue;
        }
        for c in -1isize..=7 {
            let x = column as isize + c;
            if x <= -1 || count <= x {
                continue;
            }
            let on = ((0..=6).contains(&r) && (c == 0 || c == 6))
                || ((0..=6).contains(&c) && (r == 0 || r == 6))
                || ((2..=4).contains(&r) && (2..=4).contains(&c));
            modules[y as usize][x as usize] = Some(on);
        }
    }
}

fn bch_digit(mut data: u32) -> i32 {
    let mut digit = 0;
    while data != 0 {
        digit += 1;
        data >>= 1;
    }
    digit
}

fn bch_type_info(data: u32) -> u32 {
    const G15: u32 = (1 << 10) | (1 << 8) | (1 << 5) | (1 << 4) | (1 << 2) | (1 << 1) | 1;
    const MASK: u32 = (1 << 14) | (1 << 12) | (1 << 10) | (1 << 4) | (1 << 1);
    let mut d = data << 10;
    while bch_digit(d) - bch_digit(G15) >= 0 {
        d ^= G15 << (bch_digit(d) - bch_digit(G15));
    }
    ((data << 10) | d) ^ MASK
}

fn bch_type_number(data: u32) -> u32 {
    const G18: u32 =
        (1 << 12) | (1 << 11) | (1 << 10) | (1 << 9) | (1 << 8) | (1 << 5) | (1 << 2) | 1;
    let mut d = data << 12;
    while bch_digit(d) - bch_digit(G18) >= 0 {
        d ^= G18 << (bch_digit(d) - bch_digit(G18));
    }
    (data << 12) | d
}

fn masked(mask: usize, i: usize, j: usize) -> bool {
    match mask {
        0 => (i + j) % 2 == 0,
        1 => i % 2 == 0,
        2 => j % 3 == 0,
        3 => (i + j) % 3 == 0,
        4 => (i / 2 + j / 3) % 2 == 0,
        5 => (i * j) % 2 + (i * j) % 3 == 0,
        6 => ((i * j) % 2 + (i * j) % 3) % 2 == 0,
        _ => ((i * j) % 3 + (i + j) % 2) % 2 == 0,
    }
}

/// The grid for a version with the data laid in under one mask. `test` leaves the format and
/// version bits off, as the package does while it compares masks.
fn place(version: usize, data: &[u8], mask: usize, test: bool) -> Grid {
    let count = version * 4 + 17;
    let mut modules: Grid = vec![vec![None; count]; count];
    probe(&mut modules, 0, 0);
    probe(&mut modules, count - 7, 0);
    probe(&mut modules, 0, count - 7);
    // The alignment patterns.
    let positions = POSITIONS[version - 1];
    for row in positions {
        for column in positions {
            if modules[*row][*column].is_some() {
                continue;
            }
            for r in -2isize..=2 {
                for c in -2isize..=2 {
                    let on = r == -2 || r == 2 || c == -2 || c == 2 || (r == 0 && c == 0);
                    modules[(*row as isize + r) as usize][(*column as isize + c) as usize] =
                        Some(on);
                }
            }
        }
    }
    // The timing patterns.
    for r in 8..count - 8 {
        if modules[r][6].is_none() {
            modules[r][6] = Some(r % 2 == 0);
        }
    }
    for c in 8..count - 8 {
        if modules[6][c].is_none() {
            modules[6][c] = Some(c % 2 == 0);
        }
    }
    // The format bits (level M is 0).
    let bits = bch_type_info(mask as u32);
    for at in 0..15 {
        let on = !test && (bits >> at) & 1 == 1;
        if at < 6 {
            modules[at][8] = Some(on);
        } else if at < 8 {
            modules[at + 1][8] = Some(on);
        } else {
            modules[count - 15 + at][8] = Some(on);
        }
    }
    for at in 0..15 {
        let on = !test && (bits >> at) & 1 == 1;
        if at < 8 {
            modules[8][count - at - 1] = Some(on);
        } else if at < 9 {
            modules[8][15 - at - 1 + 1] = Some(on);
        } else {
            modules[8][15 - at - 1] = Some(on);
        }
    }
    modules[count - 8][8] = Some(!test);
    // The version bits.
    if version >= 7 {
        let bits = bch_type_number(version as u32);
        for at in 0..18 {
            let on = !test && (bits >> at) & 1 == 1;
            modules[at / 3][at % 3 + count - 8 - 3] = Some(on);
        }
        for at in 0..18 {
            let on = !test && (bits >> at) & 1 == 1;
            modules[at % 3 + count - 8 - 3][at / 3] = Some(on);
        }
    }
    // The data, in columns of two from the lower right, up and then down.
    let mut step: isize = -1;
    let mut row = count as isize - 1;
    let mut bit = 7isize;
    let mut byte = 0;
    let mut column = count as isize - 1;
    while column > 0 {
        if column == 6 {
            column -= 1;
        }
        loop {
            for c in 0..2 {
                let (y, x) = (row as usize, (column - c) as usize);
                if modules[y][x].is_none() {
                    let mut dark = false;
                    if byte < data.len() {
                        dark = (data[byte] >> bit) & 1 == 1;
                    }
                    if masked(mask, y, x) {
                        dark = !dark;
                    }
                    modules[y][x] = Some(dark);
                    bit -= 1;
                    if bit == -1 {
                        byte += 1;
                        bit = 7;
                    }
                }
            }
            row += step;
            if row < 0 || count as isize <= row {
                row -= step;
                step = -step;
                break;
            }
        }
        column -= 2;
    }
    modules
}

/// The package's penalty for a grid (`getLostPoint`).
fn lost_points(modules: &Grid) -> f64 {
    let count = modules.len();
    let dark = |r: usize, c: usize| modules[r][c] == Some(true);
    let mut lost = 0.0;
    for row in 0..count {
        for column in 0..count {
            let mut same = 0;
            let here = dark(row, column);
            for r in -1isize..=1 {
                let y = row as isize + r;
                if y < 0 || count as isize <= y {
                    continue;
                }
                for c in -1isize..=1 {
                    let x = column as isize + c;
                    if x < 0 || count as isize <= x || (r == 0 && c == 0) {
                        continue;
                    }
                    if here == dark(y as usize, x as usize) {
                        same += 1;
                    }
                }
            }
            if same > 5 {
                lost += f64::from(3 + same - 5);
            }
        }
    }
    for row in 0..count - 1 {
        for column in 0..count - 1 {
            let n = [
                dark(row, column),
                dark(row + 1, column),
                dark(row, column + 1),
                dark(row + 1, column + 1),
            ]
            .iter()
            .filter(|on| **on)
            .count();
            if n == 0 || n == 4 {
                lost += 3.0;
            }
        }
    }
    for row in 0..count {
        for column in 0..count.saturating_sub(6) {
            if dark(row, column)
                && !dark(row, column + 1)
                && dark(row, column + 2)
                && dark(row, column + 3)
                && dark(row, column + 4)
                && !dark(row, column + 5)
                && dark(row, column + 6)
            {
                lost += 40.0;
            }
        }
    }
    for column in 0..count {
        for row in 0..count.saturating_sub(6) {
            if dark(row, column)
                && !dark(row + 1, column)
                && dark(row + 2, column)
                && dark(row + 3, column)
                && dark(row + 4, column)
                && !dark(row + 5, column)
                && dark(row + 6, column)
            {
                lost += 40.0;
            }
        }
    }
    let mut darks = 0usize;
    for column in 0..count {
        for row in 0..count {
            if dark(row, column) {
                darks += 1;
            }
        }
    }
    let share = (100.0 * darks as f64 / count as f64 / count as f64 - 50.0).abs() / 5.0;
    lost + share * 10.0
}
