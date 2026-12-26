//! Brush packs (`.abr`, the files Photoshop and GIMP use): the picture and
//! the name of every sampled brush in one. What else a brush says (spacing,
//! pen pressure) is left out: the map maker uses them as stamps.

use anyhow::{bail, Context, Result};
use std::collections::HashMap;

/// One brush: how much ink is on each pixel, 0 (none) to 255, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Brush {
    pub name: String,
    pub w: usize,
    pub h: usize,
    pub ink: Vec<u8>,
}

/// Brushes bigger than this a side are taken for a damaged file.
const MAX_SIDE: i64 = 20_000;

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.b.len()).context("the file ends too soon")?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        let s = self.take(2)?;
        Ok(u16::from_be_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Result<u32> {
        let s = self.take(4)?;
        Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn left(&self) -> usize {
        self.b.len().saturating_sub(self.at)
    }
}

/// Where the next block starts: blocks are padded to four bytes.
fn padded(len: usize) -> usize {
    len.div_ceil(4) * 4
}

/// Read every sampled brush of a pack, handing each to `each` as it is read
/// (how far along the file, 0 to 1, with it). A brush that can't be read is
/// skipped. Returns how many were read.
pub fn read(bytes: &[u8], mut each: impl FnMut(Brush, f32)) -> Result<usize> {
    let mut r = Reader { b: bytes, at: 0 };
    let version = r.u16().context("not a brush pack")?;
    let sub = r.u16().context("not a brush pack")?;
    let total = bytes.len().max(1) as f32;
    let mut n = 0;
    match version {
        1 | 2 => {
            for i in 0..sub {
                let kind = r.u16()?;
                let size = r.u32()? as usize;
                let at = r.at;
                let body = r.take(size)?;
                // kind 1 is a round brush worked out from numbers: no picture
                if kind == 2 {
                    if let Ok(mut b) = old_brush(body, version) {
                        if b.name.is_empty() {
                            b.name = format!("Brush {}", i + 1);
                        }
                        n += 1;
                        each(b, at as f32 / total);
                    }
                }
            }
        }
        6..=10 if sub == 1 || sub == 2 => {
            let mut samples: &[u8] = &[];
            let mut start = 0;
            let mut names = HashMap::new();
            while r.left() >= 12 {
                if r.take(4)? != b"8BIM" {
                    break;
                }
                let key = r.take(4)?;
                let len = r.u32()? as usize;
                let at = r.at;
                // the last block may be cut short: what is there is still read
                let body = r.take(len.min(r.left()))?;
                match key {
                    b"samp" => (samples, start) = (body, at),
                    b"desc" => names = preset_names(body),
                    _ => {}
                }
                r.at = (at + padded(len)).min(bytes.len());
            }
            let mut s = Reader { b: samples, at: 0 };
            let mut seen = 0;
            while s.left() > 4 {
                let len = s.u32()? as usize;
                let at = s.at;
                let body = s.take(len.min(s.left()))?;
                seen += 1;
                if let Ok((id, mut b)) = new_brush(body, sub) {
                    b.name = names.get(&id).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("Brush {seen}"));
                    n += 1;
                    each(b, (start + at) as f32 / total);
                }
                s.at = (at + padded(len)).min(samples.len());
            }
        }
        _ => bail!("not a brush pack this app can read (version {version}.{sub})"),
    }
    if n == 0 {
        bail!("no picture brushes in this pack");
    }
    Ok(n)
}

fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').trim().to_string()
}

/// The names the presets give their samples, by the sample's id.
fn preset_names(desc: &[u8]) -> HashMap<String, String> {
    const PRESET: &[u8] = b"brushPreset";
    let find = |from: usize, what: &[u8]| desc.get(from..).and_then(|d| d.windows(what.len()).position(|w| w == what)).map(|i| from + i);
    let text = |from: usize, end: usize, key: &[u8]| -> Option<String> {
        let at = find(from, key).filter(|a| *a < end)? + key.len();
        let mut r = Reader { b: desc, at };
        let n = r.u32().ok()? as usize;
        Some(utf16(r.take(n.checked_mul(2)?).ok()?))
    };
    let mut out = HashMap::new();
    let mut at = find(0, PRESET);
    while let Some(a) = at {
        let from = a + PRESET.len();
        let next = find(from, PRESET);
        let end = next.unwrap_or(desc.len());
        if let (Some(name), Some(id)) = (text(from, end, b"Nm  TEXT"), text(from, end, b"sampledDataTEXT")) {
            out.entry(id).or_insert(name);
        }
        at = next;
    }
    out
}

/// A brush of versions 6 to 10, with its id.
fn new_brush(body: &[u8], sub: u16) -> Result<(String, Brush)> {
    let mut r = Reader { b: body, at: 0 };
    let n = r.u8()? as usize;
    let id = String::from_utf8_lossy(r.take(n)?).trim_end_matches('\0').to_string();
    r.at = if sub == 1 { 47 } else { 301 };
    Ok((id, picture(&mut r)?))
}

/// A brush of versions 1 and 2.
fn old_brush(body: &[u8], version: u16) -> Result<Brush> {
    let mut r = Reader { b: body, at: 0 };
    r.take(6)?; // unused, spacing
    let mut name = String::new();
    if version == 2 {
        let n = r.u32()? as usize;
        name = utf16(r.take(n.checked_mul(2).context("a bad name")?)?);
    }
    r.take(1 + 8)?; // smoothing, the bounds in short numbers
    Ok(Brush { name, ..picture(&mut r)? })
}

/// Bounds, depth, packing, then the pixels.
fn picture(r: &mut Reader) -> Result<Brush> {
    let mut side = || -> Result<i64> { Ok(r.u32()? as i32 as i64) };
    let (top, left, bottom, right) = (side()?, side()?, side()?, side()?);
    let (w, h) = (right - left, bottom - top);
    if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) {
        bail!("a brush with no size");
    }
    let (w, h) = (w as usize, h as usize);
    let depth = r.u16()? as usize;
    if depth != 8 && depth != 16 {
        bail!("{depth} bits a pixel");
    }
    let wide = w * depth / 8;
    let packed = r.u8()? == 1;
    // every row takes at least two bytes: a size the file can't hold is damage
    if r.left() < h * 2 && (packed || r.left() < h * wide) {
        bail!("the file ends too soon");
    }
    let mut ink = Vec::new();
    let mut add = |row: &[u8]| ink.extend(row.chunks(depth / 8).map(|c| c[0]));
    if packed {
        let lens: Vec<usize> = (0..h).map(|_| r.u16().map(|n| n as usize)).collect::<Result<_>>()?;
        let mut row = Vec::with_capacity(wide);
        for len in lens {
            row.clear();
            unpack(r.take(len)?, &mut row, wide);
            add(&row);
        }
    } else {
        for _ in 0..h {
            add(r.take(wide)?);
        }
    }
    Ok(Brush { name: String::new(), w, h, ink })
}

/// PackBits: a count then that many bytes, or a count and one byte to repeat.
/// `row` ends up exactly `wide` long.
fn unpack(src: &[u8], row: &mut Vec<u8>, wide: usize) {
    let mut i = 0;
    while i < src.len() && row.len() < wide {
        let n = src[i] as i8;
        i += 1;
        if n >= 0 {
            let end = (i + n as usize + 1).min(src.len());
            row.extend_from_slice(&src[i..end]);
            i = end;
        } else if n != -128 && i < src.len() {
            row.resize(row.len() + (1 - n as isize) as usize, src[i]);
            i += 1;
        }
    }
    row.resize(wide, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        let mut o = ((s.len() + 1) as u32).to_be_bytes().to_vec();
        s.encode_utf16().chain([0]).for_each(|u| o.extend(u.to_be_bytes()));
        o
    }

    fn head(w: i32, h: i32, depth: u16, packed: u8) -> Vec<u8> {
        let mut o = Vec::new();
        for v in [0, 0, h, w] {
            o.extend(v.to_be_bytes());
        }
        o.extend(depth.to_be_bytes());
        o.push(packed);
        o
    }

    #[test]
    fn a_new_pack_gives_its_brushes_and_their_names() {
        let id = "$f361fd7f-8c3a-11e4-9a2e-0123456789ab";
        let sample = |id: &str, pixels: Vec<u8>| {
            let mut b = vec![id.len() as u8];
            b.extend(id.bytes());
            b.resize(301, 0);
            b.extend(pixels);
            let mut o = (b.len() as u32).to_be_bytes().to_vec();
            o.extend(&b);
            o.resize(padded(o.len()), 0);
            o
        };
        // 4×2, packed: three of 200 then one 7; a run of 4 clear
        let mut one = head(4, 2, 8, 1);
        one.extend([0, 4, 0, 2, 254, 200, 0, 7, 253, 0]);
        // 2×1, 16 bits, as it is
        let mut two = head(2, 1, 16, 0);
        two.extend([255, 1, 16, 2]);
        // and one that is damaged
        let samples = [sample(id, one), sample("$other", head(9, 9, 8, 0)), sample("$third", two)].concat();
        let mut desc = b"..brushPreset....Nm  TEXT".to_vec();
        desc.extend(text("Deadly lagoon"));
        desc.extend(b"....Nm  TEXT");
        desc.extend(text("Sampled Brush 1"));
        desc.extend(b"sampledDataTEXT");
        desc.extend(text(id));
        let mut f = vec![0, 10, 0, 2];
        for (key, body) in [(b"samp", samples), (b"desc", desc)] {
            f.extend(b"8BIM");
            f.extend(key);
            f.extend((body.len() as u32).to_be_bytes());
            f.extend(&body);
            f.resize(padded(f.len()), 0);
        }
        let mut got = Vec::new();
        assert_eq!(read(&f, |b, _| got.push(b)).unwrap(), 2);
        assert_eq!(got[0], Brush { name: "Deadly lagoon".into(), w: 4, h: 2, ink: vec![200, 200, 200, 7, 0, 0, 0, 0] });
        assert_eq!(got[1], Brush { name: "Brush 3".into(), w: 2, h: 1, ink: vec![255, 16] });
        // cut short anywhere, it never crashes
        for n in 0..f.len() {
            let _ = read(&f[..n], |_, _| {});
        }
    }

    #[test]
    fn an_old_pack_is_read_too() {
        let mut b = vec![0; 6];
        b.extend(text("Tower"));
        b.extend([0; 9]);
        b.extend(head(2, 2, 8, 0));
        b.extend([1, 2, 3, 4]);
        let mut f = vec![0, 2, 0, 2, 0, 1, 0, 0, 0, 2, 9, 9, 0, 2];
        f.extend((b.len() as u32).to_be_bytes());
        f.extend(&b);
        let mut got = Vec::new();
        assert_eq!(read(&f, |b, _| got.push(b)).unwrap(), 1);
        assert_eq!(got[0], Brush { name: "Tower".into(), w: 2, h: 2, ink: vec![1, 2, 3, 4] });
        assert!(read(b"not brushes at all", |_, _| {}).is_err());
    }
}
