//! Build script: generate the application icons, then run tauri-build.
//!
//! The icon set is generated here (pure Rust, no binary assets in the
//! repository) so `tauri::generate_context!` and the bundler always find
//! `icons/icon.png`, the sized PNGs, `icon.ico` and `icon.icns`, on every
//! platform, from a clean checkout. Design: a white gamepad with a play
//! triangle on OmniPlay's dark navy / violet Big Screen palette.

use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir =
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR set by Cargo");
    let icons_dir = PathBuf::from(manifest_dir).join("icons");
    if let Err(error) = generate_icons(&icons_dir) {
        panic!("failed to generate OmniPlay icons: {}", error);
    }
    tauri_build::build()
}

fn generate_icons(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let png = |size: u32| encode_png(size, size, &render(size));
    let sizes: [(&str, u32); 8] = [
        ("32x32.png", 32),
        ("64x64.png", 64),
        ("128x128.png", 128),
        ("128x128@2x.png", 256),
        ("256x256.png", 256),
        ("512x512.png", 512),
        ("1024x1024.png", 1024),
        ("icon.png", 512),
    ];
    for (name, size) in sizes {
        fs::write(dir.join(name), png(size))?;
    }
    fs::write(
        dir.join("icon.ico"),
        encode_ico(&[16, 24, 32, 48, 64, 128, 256]),
    )?;
    fs::write(dir.join("icon.icns"), encode_icns())?;
    Ok(())
}

// ---------------------------------------------------------------- drawing

type Rgba = [u8; 4];
const WHITE: Rgba = [245, 247, 255, 255];
const PANEL: Rgba = [32, 40, 68, 255];
const VIOLET: Rgba = [124, 92, 255, 255];

/// Render the icon at `size` x `size`, supersampled 2x for smooth edges.
/// Coordinates below are in a 1024-unit design space.
fn render(size: u32) -> Vec<u8> {
    let ss = 2u32;
    let big = size * ss;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0u32; 4];
            for dy in 0..ss {
                for dx in 0..ss {
                    let u = (x * ss + dx) as f32 / big as f32 * 1024.0;
                    let v = (y * ss + dy) as f32 / big as f32 * 1024.0;
                    let px = sample(u, v);
                    for i in 0..4 {
                        acc[i] += px[i] as u32;
                    }
                }
            }
            let n = ss * ss;
            let idx = ((y * size + x) * 4) as usize;
            for i in 0..4 {
                out[idx + i] = (acc[i] / n) as u8;
            }
        }
    }
    out
}

fn in_rounded_rect(u: f32, v: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    if u < x0 || u > x1 || v < y0 || v > y1 {
        return false;
    }
    let cx = u.clamp(x0 + r, x1 - r);
    let cy = v.clamp(y0 + r, y1 - r);
    (u - cx).powi(2) + (v - cy).powi(2) <= r * r
}

fn in_circle(u: f32, v: f32, cx: f32, cy: f32, r: f32) -> bool {
    (u - cx).powi(2) + (v - cy).powi(2) <= r * r
}

fn sample(u: f32, v: f32) -> Rgba {
    if !in_rounded_rect(u, v, 32.0, 32.0, 992.0, 992.0, 220.0) {
        return [0, 0, 0, 0];
    }
    // Vertical navy gradient background.
    let t = v / 1024.0;
    let mut color: Rgba = [
        (28.0 + 20.0 * t) as u8,
        (36.0 + 10.0 * t) as u8,
        (64.0 + 40.0 * t) as u8,
        255,
    ];
    // Violet border ring.
    if !in_rounded_rect(u, v, 46.0, 46.0, 978.0, 978.0, 206.0) {
        color = VIOLET;
    }
    // Gamepad grips and body.
    if in_circle(u, v, 250.0, 635.0, 150.0)
        || in_circle(u, v, 774.0, 635.0, 150.0)
        || in_rounded_rect(u, v, 180.0, 340.0, 844.0, 700.0, 180.0)
    {
        color = WHITE;
    }
    // Inner panel.
    if in_rounded_rect(u, v, 220.0, 380.0, 804.0, 660.0, 140.0) {
        color = PANEL;
    }
    // D-pad.
    if in_rounded_rect(u, v, 322.0, 410.0, 398.0, 630.0, 24.0)
        || in_rounded_rect(u, v, 250.0, 482.0, 470.0, 558.0, 24.0)
    {
        color = WHITE;
    }
    // Play triangle.
    if u >= 482.0 && u <= 545.0 {
        let half = (u - 482.0) / 63.0 * 35.0;
        if v >= 465.0 - (35.0 - half) && v <= 465.0 + (35.0 - half) {
            color = VIOLET;
        }
    }
    // Action buttons.
    for (bx, by, c) in [
        (664.0, 430.0, [255, 90, 90, 255]),
        (744.0, 510.0, [255, 200, 60, 255]),
        (664.0, 590.0, [80, 220, 140, 255]),
        (584.0, 510.0, [90, 160, 255, 255]),
    ] {
        if in_circle(u, v, bx, by, 42.0) {
            color = c;
        }
    }
    // Analog sticks.
    for sx in [470.0, 554.0] {
        if in_circle(u, v, sx, 630.0, 34.0) {
            color = VIOLET;
        }
        if in_circle(u, v, sx, 630.0, 16.0) {
            color = WHITE;
        }
    }
    color
}

// ---------------------------------------------------------------- encoders

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// Minimal PNG encoder: RGBA8, per-row filter choice, DEFLATE (fixed
/// Huffman with greedy LZ77) implemented below. No external crates, so the
/// build script stays dependency-free.
fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = (width * 4) as usize;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for y in 0..height as usize {
        let row = &rgba[y * stride..(y + 1) * stride];
        let prev: &[u8] = if y == 0 {
            &[]
        } else {
            &rgba[(y - 1) * stride..y * stride]
        };
        // Try None / Sub / Up filters, keep the lowest sum of absolute
        // signed bytes (standard heuristic).
        let mut best: (u64, u8, Vec<u8>) = (u64::MAX, 0, Vec::new());
        for filter in [0u8, 1, 2] {
            let mut filtered = Vec::with_capacity(stride);
            let mut score = 0u64;
            for i in 0..stride {
                let left = if i >= 4 { row[i - 4] } else { 0 };
                let up = if prev.is_empty() { 0 } else { prev[i] };
                let byte = match filter {
                    1 => row[i].wrapping_sub(left),
                    2 => row[i].wrapping_sub(up),
                    _ => row[i],
                };
                score += (byte as i8).unsigned_abs() as u64;
                filtered.push(byte);
            }
            if score < best.0 {
                best = (score, filter, filtered);
            }
        }
        raw.push(best.1);
        raw.extend_from_slice(&best.2);
    }
    let mut zlib = vec![0x78, 0x9C];
    zlib.extend_from_slice(&deflate(&raw));
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    write_chunk(&mut png, b"IHDR", &ihdr);
    write_chunk(&mut png, b"IDAT", &zlib);
    write_chunk(&mut png, b"IEND", &[]);
    png
}

struct BitWriter {
    bytes: Vec<u8>,
    acc: u32,
    bits: u32,
}

impl BitWriter {
    fn new() -> Self {
        BitWriter {
            bytes: Vec::new(),
            acc: 0,
            bits: 0,
        }
    }
    /// Write `count` low bits of `value`, LSB first (DEFLATE order).
    fn write(&mut self, value: u32, count: u32) {
        self.acc |= value << self.bits;
        self.bits += count;
        while self.bits >= 8 {
            self.bytes.push(self.acc as u8);
            self.acc >>= 8;
            self.bits -= 8;
        }
    }
    /// Write a Huffman code, which DEFLATE stores MSB first.
    fn write_code(&mut self, code: u32, count: u32) {
        let reversed = code.reverse_bits() >> (32 - count);
        self.write(reversed, count);
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push(self.acc as u8);
        }
        self.bytes
    }
}

fn literal_code(symbol: u32) -> (u32, u32) {
    match symbol {
        0..=143 => (0x30 + symbol, 8),
        144..=255 => (0x190 + (symbol - 144), 9),
        256..=279 => (symbol - 256, 7),
        _ => (0xC0 + (symbol - 280), 8),
    }
}

const LENGTH_BASE: [u32; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u32; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// DEFLATE stream: one fixed-Huffman block, greedy LZ77 matches.
fn deflate(data: &[u8]) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(1, 1); // BFINAL
    w.write(1, 2); // BTYPE = fixed Huffman
                   // Hash table of the latest position for each 3-byte sequence.
    let mut table = vec![usize::MAX; 1 << 15];
    let hash = |i: usize| -> usize {
        let v = (data[i] as usize) << 16 | (data[i + 1] as usize) << 8 | data[i + 2] as usize;
        (v.wrapping_mul(0x9E37_79B1) >> 17) & 0x7FFF
    };
    let mut i = 0usize;
    while i < data.len() {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;
        if i + 3 <= data.len() {
            let candidate = table[hash(i)];
            if candidate != usize::MAX && i - candidate <= 32768 {
                let max_len = (data.len() - i).min(258);
                let mut len = 0;
                while len < max_len && data[candidate + len] == data[i + len] {
                    len += 1;
                }
                if len >= 3 {
                    best_len = len;
                    best_dist = i - candidate;
                }
            }
            table[hash(i)] = i;
        }
        if best_len >= 3 {
            let mut symbol = 28usize;
            while LENGTH_BASE[symbol] as usize > best_len {
                symbol -= 1;
            }
            let (code, bits) = literal_code(257 + symbol as u32);
            w.write_code(code, bits);
            if LENGTH_EXTRA[symbol] > 0 {
                w.write(
                    (best_len - LENGTH_BASE[symbol] as usize) as u32,
                    LENGTH_EXTRA[symbol],
                );
            }
            let mut dist_symbol = 29usize;
            while DIST_BASE[dist_symbol] as usize > best_dist {
                dist_symbol -= 1;
            }
            w.write_code(dist_symbol as u32, 5);
            if DIST_EXTRA[dist_symbol] > 0 {
                w.write(
                    (best_dist - DIST_BASE[dist_symbol] as usize) as u32,
                    DIST_EXTRA[dist_symbol],
                );
            }
            // Index the positions covered by the match too.
            for j in (i + 1)..(i + best_len).min(data.len().saturating_sub(2)) {
                table[hash(j)] = j;
            }
            i += best_len;
        } else {
            let (code, bits) = literal_code(data[i] as u32);
            w.write_code(code, bits);
            i += 1;
        }
    }
    let (code, bits) = literal_code(256); // end of block
    w.write_code(code, bits);
    w.finish()
}

fn write_chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend_from_slice(&(data.len() as u32).to_be_bytes());
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let mut crc_data = kind.to_vec();
    crc_data.extend_from_slice(data);
    png.extend_from_slice(&crc32(&crc_data).to_be_bytes());
}

/// Windows ICO wrapping PNG entries.
fn encode_ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&s| encode_png(s, s, &render(s)))
        .collect();
    let mut ico = Vec::new();
    ico.extend_from_slice(&[0, 0, 1, 0]); // reserved, type=icon
    ico.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len();
    for (i, &size) in sizes.iter().enumerate() {
        let dim = if size >= 256 { 0 } else { size as u8 };
        ico.extend_from_slice(&[dim, dim, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        ico.extend_from_slice(&(images[i].len() as u32).to_le_bytes());
        ico.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += images[i].len();
    }
    for image in images {
        ico.extend_from_slice(&image);
    }
    ico
}

/// macOS ICNS wrapping PNG entries (ic07=128, ic08=256, ic09=512,
/// ic10=1024).
fn encode_icns() -> Vec<u8> {
    let entries: [(&[u8; 4], u32); 4] = [
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
    ];
    let mut body = Vec::new();
    for (kind, size) in entries {
        let png = encode_png(size, size, &render(size));
        body.extend_from_slice(kind);
        body.extend_from_slice(&((png.len() + 8) as u32).to_be_bytes());
        body.extend_from_slice(&png);
    }
    let mut icns = Vec::new();
    icns.extend_from_slice(b"icns");
    icns.extend_from_slice(&((body.len() + 8) as u32).to_be_bytes());
    icns.extend_from_slice(&body);
    icns
}
