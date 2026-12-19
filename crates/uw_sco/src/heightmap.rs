//! Heightmap interchange (S19d, P2-D2): 16-bit grayscale PNG + JSON metadata.
//!
//! Format: `uw-heightmap/1` — an 8/16-bit grayscale, non-interlaced PNG whose
//! row 0 is the north/top row of the elevation grid (`x` column, `y` row),
//! plus a JSON sidecar `{ "format": "uw-heightmap/1", "width", "height",
//! "minHeight", "maxHeight", "rowOrder": "top-left", "scale": "linear" }`.
//! Heights reconstruct as `minHeight + sample / 65535 * (maxHeight -
//! minHeight)`; the sidecar min/max make the mapping clip-free (16-bit
//! quantization only). The PNG codec is self-contained (stored-deflate
//! encoder, full inflate decoder) so `uw_sco` stays dependency-free.

use crate::edit::EditError;
use crate::terrain::{ELEV_MAX, ELEV_MIN};

pub const MAX_PNG_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_PNG_DIM: u32 = 16_384;
pub const MAX_PNG_RAW_BYTES: usize = 256 * 1024 * 1024;
pub const HEIGHTMAP_FORMAT: &str = "uw-heightmap/1";

const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, slot) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        let idx = ((crc ^ b as u32) & 0xFF) as usize;
        crc = table[idx] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

#[derive(Clone, Debug, PartialEq)]
pub struct PngGray {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    /// Normalized 16-bit samples (`8-bit * 257` for 8-bit files).
    pub samples: Vec<u16>,
}

/// Encodes 16-bit grayscale samples as a valid PNG (filter 0, stored deflate).
pub fn encode_png_gray16(width: u32, height: u32, samples: &[u16]) -> Result<Vec<u8>, EditError> {
    if width == 0 || height == 0 || width > MAX_PNG_DIM || height > MAX_PNG_DIM {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-SIZE",
            format!("heightmap boyutu geçersiz: {width}×{height}"),
        ));
    }
    let total = width as usize * height as usize;
    if samples.len() != total {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-SIZE",
            format!(
                "heightmap örnek sayısı {} boyutla ({width}×{height}) uyuşmuyor",
                samples.len()
            ),
        ));
    }
    let stride = width as usize * 2;
    let raw_len = (stride + 1) * height as usize;
    if raw_len > MAX_PNG_RAW_BYTES {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-SIZE",
            "heightmap ham boyutu sınırı aşıyor",
        ));
    }
    let mut raw = Vec::with_capacity(raw_len);
    for row in 0..height as usize {
        raw.push(0u8); // filter: none
        for col in 0..width as usize {
            raw.extend_from_slice(&samples[row * width as usize + col].to_be_bytes());
        }
    }
    // zlib stream with stored deflate blocks.
    let mut z = Vec::with_capacity(raw.len() + raw.len() / 65535 * 5 + 16);
    z.push(0x78);
    z.push(0x01);
    let mut offset = 0usize;
    if raw.is_empty() {
        z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    while offset < raw.len() {
        let chunk = (raw.len() - offset).min(65535);
        let last = offset + chunk >= raw.len();
        z.push(if last { 1 } else { 0 });
        let len = chunk as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(&raw[offset..offset + chunk]);
        offset += chunk;
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(z.len() + 64);
    out.extend_from_slice(&PNG_SIG);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(16); // bit depth
    ihdr.push(0); // color type: grayscale
    ihdr.push(0); // compression
    ihdr.push(0); // filter method
    ihdr.push(0); // interlace: none
    push_chunk(&mut out, b"IHDR", &ihdr);
    push_chunk(&mut out, b"IDAT", &z);
    push_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

struct BitReader<'a> {
    data: &'a [u8],
    byte: usize,
    bit: u32,
    bits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        BitReader {
            data,
            byte: 0,
            bit: 0,
            bits: 0,
        }
    }
    fn need(&mut self, n: u32) -> Result<(), EditError> {
        if self.bits >= n {
            return Ok(());
        }
        while self.bits < n {
            let b = *self.data.get(self.byte).ok_or_else(|| {
                EditError::new("SCO-E-HEIGHTMAP-PNG", "PNG sıkıştırılmış verisi kesik")
            })?;
            self.byte += 1;
            self.bit |= (b as u32) << self.bits;
            self.bits += 8;
        }
        Ok(())
    }
    fn read(&mut self, n: u32) -> Result<u32, EditError> {
        if n == 0 {
            return Ok(0);
        }
        self.need(n)?;
        let v = self.bit & ((1u32 << n) - 1);
        self.bit >>= n;
        self.bits -= n;
        Ok(v)
    }
    fn align_byte(&mut self) {
        let drop = self.bits % 8;
        self.bit >>= drop;
        self.bits -= drop;
    }
    fn read_aligned_u8(&mut self) -> Result<u8, EditError> {
        // Caller must have aligned; drain whole bytes from the bit buffer.
        if self.bits >= 8 {
            let v = (self.bit & 0xFF) as u8;
            self.bit >>= 8;
            self.bits -= 8;
            return Ok(v);
        }
        let b = *self.data.get(self.byte).ok_or_else(|| {
            EditError::new("SCO-E-HEIGHTMAP-PNG", "PNG sıkıştırılmış verisi kesik")
        })?;
        self.byte += 1;
        Ok(b)
    }
}

#[derive(Clone)]
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn build(lengths: &[u8]) -> Result<Huffman, EditError> {
        let mut counts = [0u16; 16];
        for &l in lengths {
            if l as usize >= counts.len() {
                return Err(EditError::new(
                    "SCO-E-HEIGHTMAP-PNG",
                    "PNG Huffman kod uzunluğu geçersiz",
                ));
            }
            if l > 0 {
                counts[l as usize] += 1;
            }
        }
        // Reject oversubscribed trees.
        let mut left: i32 = 1;
        for len in 1..=15 {
            left <<= 1;
            left -= counts[len] as i32;
            if left < 0 {
                return Err(EditError::new(
                    "SCO-E-HEIGHTMAP-PNG",
                    "PNG Huffman ağacı aşırı dolu",
                ));
            }
        }
        let mut offsets = [0u16; 16];
        let mut sum = 0u16;
        for len in 1..16 {
            offsets[len] = sum;
            sum += counts[len];
        }
        let mut symbols = vec![0u16; sum as usize];
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                let slot = offsets[l as usize] as usize;
                symbols[slot] = sym as u16;
                offsets[l as usize] += 1;
            }
        }
        Ok(Huffman { counts, symbols })
    }
    fn decode(&self, br: &mut BitReader) -> Result<u16, EditError> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..16 {
            code |= br.read(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                let sym = *self.symbols.get((index + (code - first)) as usize).ok_or_else(
                    || EditError::new("SCO-E-HEIGHTMAP-PNG", "PNG Huffman sembolü geçersiz"),
                )?;
                return Ok(sym);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "PNG Huffman kodu çözülemedi",
        ))
    }
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CL_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn fixed_tables() -> Result<(Huffman, Huffman), EditError> {
    let mut lit = [0u8; 288];
    for (i, slot) in lit.iter_mut().enumerate() {
        *slot = if i <= 143 {
            8
        } else if i <= 255 {
            9
        } else if i <= 279 {
            7
        } else {
            8
        };
    }
    let dist = [5u8; 32];
    Ok((Huffman::build(&lit)?, Huffman::build(&dist)?))
}

fn dynamic_tables(br: &mut BitReader) -> Result<(Huffman, Huffman), EditError> {
    let hlit = br.read(5)? as usize + 257;
    let hdist = br.read(5)? as usize + 1;
    let hclen = br.read(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "PNG dinamik Huffman başlığı geçersiz",
        ));
    }
    let mut cl = [0u8; 19];
    for i in 0..hclen {
        cl[CL_ORDER[i]] = br.read(3)? as u8;
    }
    let cl_tree = Huffman::build(&cl)?;
    let total = hlit + hdist;
    let mut lengths = vec![0u8; total];
    let mut i = 0usize;
    while i < total {
        let sym = cl_tree.decode(br)?;
        match sym {
            0..=15 => {
                lengths[i] = sym as u8;
                i += 1;
            }
            16 => {
                if i == 0 {
                    return Err(EditError::new(
                        "SCO-E-HEIGHTMAP-PNG",
                        "PNG kod uzunluğu tekrarı başta geçersiz",
                    ));
                }
                let prev = lengths[i - 1];
                let repeat = br.read(2)? as usize + 3;
                if i + repeat > total {
                    return Err(EditError::new(
                        "SCO-E-HEIGHTMAP-PNG",
                        "PNG kod uzunluğu tekrarı taşıyor",
                    ));
                }
                for slot in &mut lengths[i..i + repeat] {
                    *slot = prev;
                }
                i += repeat;
            }
            17 => {
                let repeat = br.read(3)? as usize + 3;
                if i + repeat > total {
                    return Err(EditError::new(
                        "SCO-E-HEIGHTMAP-PNG",
                        "PNG sıfır uzunluk tekrarı taşıyor",
                    ));
                }
                i += repeat;
            }
            18 => {
                let repeat = br.read(7)? as usize + 11;
                if i + repeat > total {
                    return Err(EditError::new(
                        "SCO-E-HEIGHTMAP-PNG",
                        "PNG sıfır uzunluk tekrarı taşıyor",
                    ));
                }
                i += repeat;
            }
            _ => {
                return Err(EditError::new(
                    "SCO-E-HEIGHTMAP-PNG",
                    "PNG kod uzunluğu sembolü geçersiz",
                ))
            }
        }
    }
    if lengths[256] == 0 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "PNG bitiş sembolü eksik",
        ));
    }
    let lit = Huffman::build(&lengths[..hlit])?;
    let dist = Huffman::build(&lengths[hlit..])?;
    Ok((lit, dist))
}

fn inflate_zlib(data: &[u8], limit: usize) -> Result<Vec<u8>, EditError> {
    if data.len() < 6 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "PNG zlib akışı çok kısa",
        ));
    }
    let cmf = data[0];
    let flg = data[1];
    if cmf & 0x0F != 8 || ((cmf as u16) << 8 | flg as u16) % 31 != 0 || flg & 0x20 != 0 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "PNG zlib başlığı desteklenmiyor",
        ));
    }
    let mut br = BitReader::new(&data[2..]);
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = br.read(1)?;
        let btype = br.read(2)?;
        match btype {
            0 => {
                br.align_byte();
                let lo = br.read_aligned_u8()? as u16;
                let hi = br.read_aligned_u8()? as u16;
                let len = lo | (hi << 8);
                let nlo = br.read_aligned_u8()? as u16;
                let nhi = br.read_aligned_u8()? as u16;
                let nlen = nlo | (nhi << 8);
                if len != !nlen {
                    return Err(EditError::new(
                        "SCO-E-HEIGHTMAP-PNG",
                        "PNG saklanan blok uzunluğu bozuk",
                    ));
                }
                if out.len() + len as usize > limit {
                    return Err(EditError::new(
                        "SCO-E-HEIGHTMAP-PNG",
                        "PNG açılmış veri sınırı aşıyor",
                    ));
                }
                for _ in 0..len {
                    out.push(br.read_aligned_u8()?);
                }
            }
            1 | 2 => {
                let (lit, dist) = if btype == 1 {
                    fixed_tables()?
                } else {
                    dynamic_tables(&mut br)?
                };
                loop {
                    let sym = lit.decode(&mut br)?;
                    if sym < 256 {
                        if out.len() + 1 > limit {
                            return Err(EditError::new(
                                "SCO-E-HEIGHTMAP-PNG",
                                "PNG açılmış veri sınırı aşıyor",
                            ));
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else if sym <= 285 {
                        let idx = (sym - 257) as usize;
                        let len =
                            LEN_BASE[idx] as usize + br.read(LEN_EXTRA[idx])? as usize;
                        let dsym = dist.decode(&mut br)? as usize;
                        if dsym >= 30 {
                            return Err(EditError::new(
                                "SCO-E-HEIGHTMAP-PNG",
                                "PNG mesafe sembolü geçersiz",
                            ));
                        }
                        let d = DIST_BASE[dsym] as usize + br.read(DIST_EXTRA[dsym])? as usize;
                        if d == 0 || d > out.len() {
                            return Err(EditError::new(
                                "SCO-E-HEIGHTMAP-PNG",
                                "PNG geriye referans aralık dışı",
                            ));
                        }
                        if out.len() + len > limit {
                            return Err(EditError::new(
                                "SCO-E-HEIGHTMAP-PNG",
                                "PNG açılmış veri sınırı aşıyor",
                            ));
                        }
                        for _ in 0..len {
                            let b = out[out.len() - d];
                            out.push(b);
                        }
                    } else {
                        return Err(EditError::new(
                            "SCO-E-HEIGHTMAP-PNG",
                            "PNG uzunluk sembolü geçersiz",
                        ));
                    }
                }
            }
            _ => {
                return Err(EditError::new(
                    "SCO-E-HEIGHTMAP-PNG",
                    "PNG deflate blok türü geçersiz",
                ))
            }
        }
        if last == 1 {
            break;
        }
    }
    // Verify Adler-32 (next 4 big-endian bytes after the aligned stream).
    br.align_byte();
    let mut a = [0u8; 4];
    for slot in &mut a {
        *slot = br.read_aligned_u8()?;
    }
    let want = u32::from_be_bytes(a);
    if adler32(&out) != want {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "PNG zlib sağlaması (Adler-32) uyuşmuyor",
        ));
    }
    Ok(out)
}

/// Decodes a non-interlaced 8/16-bit grayscale PNG (all five filter types).
pub fn decode_png_gray(bytes: &[u8]) -> Result<PngGray, EditError> {
    if bytes.len() > MAX_PNG_BYTES {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-SIZE",
            format!("PNG {} bayt; sınır {MAX_PNG_BYTES} bayt", bytes.len()),
        ));
    }
    if bytes.len() < 8 || bytes[0..8] != PNG_SIG {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "dosya PNG değil (imza yok)",
        ));
    }
    let mut at = 8usize;
    let mut ihdr: Option<(u32, u32, u8, u8, u8, u8)> = None;
    let mut idat: Vec<u8> = Vec::new();
    let mut seen_iend = false;
    while at + 8 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
            as usize;
        let kind = &bytes[at + 4..at + 8];
        let data_start = at + 8;
        let data_end = data_start.checked_add(len).ok_or_else(|| {
            EditError::new("SCO-E-HEIGHTMAP-PNG", "PNG parça boyu taşıyor")
        })?;
        let crc_end = data_end.checked_add(4).ok_or_else(|| {
            EditError::new("SCO-E-HEIGHTMAP-PNG", "PNG parça boyu taşıyor")
        })?;
        if crc_end > bytes.len() {
            return Err(EditError::new(
                "SCO-E-HEIGHTMAP-PNG",
                "PNG parçası kesik",
            ));
        }
        let want_crc = u32::from_be_bytes([
            bytes[data_end],
            bytes[data_end + 1],
            bytes[data_end + 2],
            bytes[data_end + 3],
        ]);
        if crc32(&bytes[at + 4..data_end]) != want_crc {
            return Err(EditError::new(
                "SCO-E-HEIGHTMAP-PNG",
                "PNG parça sağlaması (CRC) uyuşmuyor",
            ));
        }
        let data = &bytes[data_start..data_end];
        if kind == b"IHDR" {
            if ihdr.is_some() || data.len() != 13 {
                return Err(EditError::new(
                    "SCO-E-HEIGHTMAP-PNG",
                    "PNG IHDR başlığı geçersiz",
                ));
            }
            if at != 8 {
                return Err(EditError::new(
                    "SCO-E-HEIGHTMAP-PNG",
                    "PNG IHDR ilk parça olmalı",
                ));
            }
            let w = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
            let h = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
            ihdr = Some((w, h, data[8], data[9], data[10], data[12]));
        } else if kind == b"IDAT" {
            if ihdr.is_none() {
                return Err(EditError::new(
                    "SCO-E-HEIGHTMAP-PNG",
                    "PNG IDAT başlıktan önce geldi",
                ));
            }
            if idat.len() + data.len() > MAX_PNG_BYTES {
                return Err(EditError::new(
                    "SCO-E-HEIGHTMAP-SIZE",
                    "PNG sıkıştırılmış verisi sınırı aşıyor",
                ));
            }
            idat.extend_from_slice(data);
        } else if kind == b"IEND" {
            seen_iend = true;
            break;
        }
        at = crc_end;
    }
    if !seen_iend {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "PNG IEND parçası yok (kesik dosya)",
        ));
    }
    let (w, h, depth, color, compression, interlace) = ihdr.ok_or_else(|| {
        EditError::new("SCO-E-HEIGHTMAP-PNG", "PNG IHDR parçası yok")
    })?;
    if w == 0 || h == 0 || w > MAX_PNG_DIM || h > MAX_PNG_DIM {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-SIZE",
            format!("PNG boyutu geçersiz: {w}×{h}"),
        ));
    }
    if color != 0 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "PNG gri tonlamalı olmalı (renk türü 0); heightmap 16-bit gri bekler",
        ));
    }
    if depth != 8 && depth != 16 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            format!("PNG bit derinliği {depth}; yalnız 8/16 kabul edilir"),
        ));
    }
    if compression != 0 || interlace != 0 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            "PNG sıkıştırma yöntemi ya da geçmeli (interlaced) biçim desteklenmiyor",
        ));
    }
    let bpp = if depth == 16 { 2usize } else { 1usize };
    let stride = w as usize * bpp;
    let raw_len = (stride + 1)
        .checked_mul(h as usize)
        .ok_or_else(|| EditError::new("SCO-E-HEIGHTMAP-SIZE", "PNG ham boyutu taşıyor"))?;
    if raw_len > MAX_PNG_RAW_BYTES {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-SIZE",
            "PNG açılmış boyutu sınırı aşıyor",
        ));
    }
    let raw = inflate_zlib(&idat, raw_len)?;
    if raw.len() != raw_len {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-PNG",
            format!(
                "PNG veri boyu uyuşmuyor: açılan {}, beklenen {raw_len}",
                raw.len()
            ),
        ));
    }
    let mut out = vec![0u8; stride * h as usize];
    let mut prev = vec![0u8; stride];
    for row in 0..h as usize {
        let filter = raw[row * (stride + 1)];
        let src = &raw[row * (stride + 1) + 1..row * (stride + 1) + 1 + stride];
        let mut cur = vec![0u8; stride];
        for x in 0..stride {
            let a = if x >= bpp { cur[x - bpp] as i32 } else { 0 };
            let b = prev[x] as i32;
            let c = if x >= bpp { prev[x - bpp] as i32 } else { 0 };
            let val = src[x] as i32;
            let recon = match filter {
                0 => val,
                1 => val + a,
                2 => val + b,
                3 => val + ((a + b) / 2),
                4 => {
                    let p = a + b - c;
                    let pa = (p - a).abs();
                    let pb = (p - b).abs();
                    let pc = (p - c).abs();
                    let pred = if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    };
                    val + pred
                }
                other => {
                    return Err(EditError::new(
                        "SCO-E-HEIGHTMAP-PNG",
                        format!("PNG filtre türü {other} geçersiz"),
                    ))
                }
            };
            cur[x] = (recon & 0xFF) as u8;
        }
        out[row * stride..(row + 1) * stride].copy_from_slice(&cur);
        prev = cur;
    }
    let mut samples = Vec::with_capacity(w as usize * h as usize);
    if depth == 16 {
        for pair in out.chunks_exact(2) {
            samples.push(u16::from_be_bytes([pair[0], pair[1]]));
        }
    } else {
        for b in out {
            samples.push(b as u16 * 257);
        }
    }
    Ok(PngGray {
        width: w,
        height: h,
        bit_depth: depth,
        samples,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeightmapMeta {
    pub width: u32,
    pub height: u32,
    pub min_height: f32,
    pub max_height: f32,
}

impl HeightmapMeta {
    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"format\": \"{}\",\n  \"width\": {},\n  \"height\": {},\n  \"minHeight\": {:?},\n  \"maxHeight\": {:?},\n  \"rowOrder\": \"top-left\",\n  \"scale\": \"linear\",\n  \"encoding\": \"16-bit grayscale PNG\"\n}}\n",
            HEIGHTMAP_FORMAT, self.width, self.height, self.min_height, self.max_height
        )
    }
}

fn json_number_after(text: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{key}\"");
    let pos = text.find(&needle)?;
    let rest = &text[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let end = after
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E')))
        .map(|(i, _)| i)
        .unwrap_or(after.len());
    if end == 0 {
        return None;
    }
    after[..end].parse::<f64>().ok()
}

/// Parses the JSON sidecar (unknown keys are ignored, numbers must be finite).
pub fn parse_heightmap_meta(text: &str) -> Result<HeightmapMeta, EditError> {
    if text.len() > 64 * 1024 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-META",
            "heightmap üst verisi çok büyük",
        ));
    }
    let width = json_number_after(text, "width")
        .filter(|v| v.is_finite() && *v >= 1.0 && *v <= MAX_PNG_DIM as f64)
        .ok_or_else(|| EditError::new("SCO-E-HEIGHTMAP-META", "heightmap JSON: geçersiz 'width'"))?
        as u32;
    let height = json_number_after(text, "height")
        .filter(|v| v.is_finite() && *v >= 1.0 && *v <= MAX_PNG_DIM as f64)
        .ok_or_else(|| EditError::new("SCO-E-HEIGHTMAP-META", "heightmap JSON: geçersiz 'height'"))?
        as u32;
    let min_height = json_number_after(text, "minHeight")
        .filter(|v| v.is_finite() && v.abs() <= 1_000_000.0)
        .ok_or_else(|| {
            EditError::new(
                "SCO-E-HEIGHTMAP-META",
                "heightmap JSON: geçersiz 'minHeight'",
            )
        })? as f32;
    let max_height = json_number_after(text, "maxHeight")
        .filter(|v| v.is_finite() && v.abs() <= 1_000_000.0)
        .ok_or_else(|| {
            EditError::new(
                "SCO-E-HEIGHTMAP-META",
                "heightmap JSON: geçersiz 'maxHeight'",
            )
        })? as f32;
    if max_height < min_height {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-META",
            "heightmap JSON: maxHeight minHeight'tan küçük",
        ));
    }
    Ok(HeightmapMeta {
        width,
        height,
        min_height,
        max_height,
    })
}

/// Converts elevation cells to 16-bit samples + metadata (clip-free).
pub fn elevation_to_heightmap(
    cells: &[f32],
    width: u32,
    height: u32,
) -> Result<(Vec<u16>, HeightmapMeta), EditError> {
    if width == 0 || height == 0 || cells.len() as u64 != width as u64 * height as u64 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-SIZE",
            "yükseklik ızgarası boyutla uyuşmuyor",
        ));
    }
    let mut min_h = f32::INFINITY;
    let mut max_h = f32::NEG_INFINITY;
    for &v in cells {
        if !v.is_finite() {
            return Err(EditError::new(
                "SCO-E-HEIGHTMAP-NONFINITE",
                "yükseklik ızgarasında NaN/sonsuz hücre var; heightmap dışa aktarılamaz",
            ));
        }
        if v < min_h {
            min_h = v;
        }
        if v > max_h {
            max_h = v;
        }
    }
    let mut samples = Vec::with_capacity(cells.len());
    let span = (max_h - min_h) as f64;
    for &v in cells {
        if span <= 0.0 {
            samples.push(0u16);
        } else {
            let t = ((v - min_h) as f64 / span).clamp(0.0, 1.0);
            samples.push((t * 65535.0).round() as u16);
        }
    }
    Ok((
        samples,
        HeightmapMeta {
            width,
            height,
            min_height: min_h,
            max_height: max_h,
        },
    ))
}

/// Converts 16-bit PNG samples + metadata back to f32 elevation cells.
/// Values are clamped to the safe elevation bounds; `clipped` counts cells
/// that had to be clamped.
pub fn heightmap_to_elevation(
    samples: &[u16],
    meta: &HeightmapMeta,
) -> Result<(Vec<f32>, u32), EditError> {
    if samples.len() as u64 != meta.width as u64 * meta.height as u64 {
        return Err(EditError::new(
            "SCO-E-HEIGHTMAP-SIZE",
            "heightmap örnek sayısı üst veri boyutuyla uyuşmuyor",
        ));
    }
    let span = (meta.max_height - meta.min_height) as f64;
    let mut out = Vec::with_capacity(samples.len());
    let mut clipped = 0u32;
    for &s in samples {
        let mut h = (meta.min_height as f64 + (s as f64 / 65535.0) * span) as f32;
        if !h.is_finite() {
            return Err(EditError::new(
                "SCO-E-HEIGHTMAP-NONFINITE",
                "heightmap üst verisi sonlu olmayan yükseklik üretti",
            ));
        }
        if h < ELEV_MIN {
            h = ELEV_MIN;
            clipped += 1;
        } else if h > ELEV_MAX {
            h = ELEV_MAX;
            clipped += 1;
        }
        out.push(h);
    }
    Ok((out, clipped))
}
