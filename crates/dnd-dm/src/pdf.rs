//! A small PDF writer: pages of text in embedded fonts, shapes, pictures,
//! links and bookmarks. Lengths are in points, from the page's top left.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;
use ttf_parser::{gpos, Face, GlyphId};

pub type Color = [f32; 3];

pub struct Font {
    data: &'static [u8],
    face: Face<'static>,
    /// Glyphs used, and the letter each stands for.
    used: BTreeMap<u16, char>,
    kerns: HashMap<(u16, u16), i16>,
    kern_tables: Vec<gpos::PairAdjustment<'static>>,
}

#[derive(Default)]
pub struct PageOut {
    ops: String,
    links: Vec<([f32; 4], usize, f32)>,
}

struct Image {
    w: u32,
    h: u32,
    jpg: Vec<u8>,
    /// Still to be read, and no bigger than this.
    file: Option<(std::path::PathBuf, u32)>,
}

pub struct Bookmark {
    pub title: String,
    pub depth: u8,
    pub page: usize,
    pub y: f32,
}

pub struct Pdf {
    pub w: f32,
    pub h: f32,
    pub fonts: Vec<Font>,
    /// What shows through see-through pictures.
    pub back: [f32; 3],
    images: Vec<Image>,
    pub pages: Vec<PageOut>,
    pub bookmarks: Vec<Bookmark>,
}

impl Font {
    pub fn new(data: &'static [u8]) -> Result<Self, String> {
        let face = Face::parse(data, 0).map_err(|e| e.to_string())?;
        let mut kern_tables = Vec::new();
        if let Some(t) = face.tables().gpos {
            let mut lookups: Vec<u16> = t.features.into_iter().filter(|f| f.tag == ttf_parser::Tag::from_bytes(b"kern")).flat_map(|f| f.lookup_indices).collect();
            lookups.sort();
            lookups.dedup();
            for l in lookups.into_iter().filter_map(|i| t.lookups.get(i)) {
                for s in l.subtables.into_iter::<gpos::PositioningSubtable>() {
                    if let gpos::PositioningSubtable::Pair(p) = s {
                        kern_tables.push(p);
                    }
                }
            }
        }
        Ok(Font { data, face, used: BTreeMap::new(), kerns: HashMap::new(), kern_tables })
    }

    fn kern(&mut self, a: GlyphId, b: GlyphId) -> i16 {
        if let Some(k) = self.kerns.get(&(a.0, b.0)) {
            return *k;
        }
        let mut k = 0;
        for t in &self.kern_tables {
            let Some(at) = t.coverage().get(a) else { continue };
            match t {
                gpos::PairAdjustment::Format1 { sets, .. } => {
                    if let Some((x, _)) = sets.get(at).and_then(|s| s.get(b)) {
                        k = x.x_advance;
                        break;
                    }
                }
                gpos::PairAdjustment::Format2 { classes, matrix, .. } => {
                    if let Some((x, _)) = matrix.get((classes.0.get(a), classes.1.get(b))) {
                        k = x.x_advance;
                        break;
                    }
                }
            }
        }
        if k == 0 && self.kern_tables.is_empty() {
            if let Some(t) = self.face.tables().kern {
                k = t.subtables.into_iter().filter(|s| s.horizontal && !s.variable).find_map(|s| s.glyphs_kerning(a, b)).unwrap_or(0);
            }
        }
        self.kerns.insert((a.0, b.0), k);
        k
    }

    fn glyph(&self, c: char) -> Option<GlyphId> {
        let c = match c {
            '\u{a0}' | '\u{202f}' | '\u{2009}' => ' ',
            '\u{2010}' | '\u{2011}' => '-',
            c => c,
        };
        self.face.glyph_index(c)
    }

    #[cfg(test)]
    pub fn letters(&self) -> usize {
        self.used.len()
    }

    pub fn has(&self, c: char) -> bool {
        self.glyph(c).is_some()
    }

    pub fn width(&mut self, text: &str, size: f32) -> f32 {
        let mut last = None;
        let mut w = 0i32;
        for g in text.chars().filter_map(|c| self.glyph(c)).collect::<Vec<_>>() {
            if let Some(l) = last {
                w += self.kern(l, g) as i32;
            }
            w += self.face.glyph_hor_advance(g).unwrap_or(0) as i32;
            last = Some(g);
        }
        w as f32 * size / self.face.units_per_em() as f32
    }

    /// The font with only the letters used in it.
    pub fn subset(&self) -> Vec<u8> {
        let d = self.data;
        let u16at = |o: usize| u16::from_be_bytes([d[o], d[o + 1]]);
        let u32at = |o: usize| u32::from_be_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) as usize;
        let table = |t: &[u8; 4]| (0..u16at(4) as usize).map(|i| 12 + i * 16).find(|r| &d[*r..r + 4] == t).map(|r| &d[u32at(r + 8)..u32at(r + 8) + u32at(r + 12)]);
        let (Some(head), Some(loca), Some(glyf)) = (table(b"head"), table(b"loca"), table(b"glyf")) else { return d.to_vec() };
        let long = head[51] == 1;
        let n = self.face.number_of_glyphs() as usize;
        let at = |g: usize| if long { u32::from_be_bytes(loca[g * 4..g * 4 + 4].try_into().unwrap()) as usize } else { u16::from_be_bytes([loca[g * 2], loca[g * 2 + 1]]) as usize * 2 };
        let mut keep: std::collections::BTreeSet<u16> = self.used.keys().copied().chain([0]).collect();
        let mut todo: Vec<u16> = keep.iter().copied().collect();
        while let Some(g) = todo.pop() {
            let s = &glyf[at(g as usize)..at(g as usize + 1)];
            if s.len() < 10 || i16::from_be_bytes([s[0], s[1]]) >= 0 {
                continue;
            }
            // made of other glyphs
            let mut o = 10;
            loop {
                let flags = u16::from_be_bytes([s[o], s[o + 1]]);
                let part = u16::from_be_bytes([s[o + 2], s[o + 3]]);
                if keep.insert(part) {
                    todo.push(part);
                }
                o += 4 + if flags & 1 != 0 { 4 } else { 2 } + if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 };
                if flags & 0x20 == 0 {
                    break;
                }
            }
        }
        let (mut new_glyf, mut new_loca) = (Vec::new(), Vec::new());
        for g in 0..n {
            new_loca.extend((new_glyf.len() as u32).to_be_bytes());
            if keep.contains(&(g as u16)) {
                new_glyf.extend(&glyf[at(g)..at(g + 1)]);
                while new_glyf.len() % 4 != 0 {
                    new_glyf.push(0);
                }
            }
        }
        new_loca.extend((new_glyf.len() as u32).to_be_bytes());
        let mut new_head = head.to_vec();
        new_head[51] = 1;
        let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![(*b"glyf", new_glyf), (*b"head", new_head), (*b"loca", new_loca)];
        for t in [b"cvt ", b"fpgm", b"hhea", b"hmtx", b"maxp", b"prep"] {
            if let Some(x) = table(t) {
                tables.push((*t, x.to_vec()));
            }
        }
        tables.sort();
        let count = tables.len() as u16;
        let power = 15 - count.leading_zeros() as u16;
        let mut out = vec![0, 1, 0, 0];
        for v in [count, 16 << power, power, count * 16 - (16 << power)] {
            out.extend(v.to_be_bytes());
        }
        let mut from = 12 + 16 * tables.len();
        for (tag, x) in &tables {
            let sum = x.chunks(4).fold(0u32, |a, c| a.wrapping_add(u32::from_be_bytes([c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0), *c.get(3).unwrap_or(&0)])));
            out.extend(tag);
            for v in [sum, from as u32, x.len() as u32] {
                out.extend(v.to_be_bytes());
            }
            from += x.len().div_ceil(4) * 4;
        }
        for (_, x) in &tables {
            out.extend(x);
            while out.len() % 4 != 0 {
                out.push(0);
            }
        }
        out
    }
}

fn deflate(d: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(d).and_then(|_| e.finish()).unwrap_or_default()
}

fn utf16(s: &str) -> String {
    let mut o = String::from("<FEFF");
    for u in s.encode_utf16() {
        let _ = write!(o, "{u:04X}");
    }
    o + ">"
}

/// A picture as a JPEG `most` wide at most.
fn packed(img: &image::DynamicImage, most: u32, quality: u8, back: [f32; 3]) -> (u32, u32, Vec<u8>) {
    let (w, h) = (img.width(), img.height());
    let img = if w > most {
        let tall = (h as f32 * most as f32 / w as f32).round().max(1.0) as u32;
        // quickly to about twice the size, then finely
        let near = if w > most * 3 { img.thumbnail_exact(most * 2, tall * 2) } else { img.clone() };
        near.resize_exact(most, tall, image::imageops::FilterType::Triangle)
    } else {
        img.clone()
    };
    // see-through parts show as the page
    let mut rgb = image::RgbImage::new(img.width(), img.height());
    for (x, y, p) in img.to_rgba8().enumerate_pixels() {
        let a = p[3] as f32 / 255.0;
        let m = |c: u8, b: f32| (c as f32 * a + b * (1.0 - a)) as u8;
        rgb.put_pixel(x, y, image::Rgb([m(p[0], back[0]), m(p[1], back[1]), m(p[2], back[2])]));
    }
    let mut jpg = Vec::new();
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, quality).encode_image(&rgb);
    (rgb.width(), rgb.height(), jpg)
}

impl Pdf {
    pub fn new(w: f32, h: f32, fonts: Vec<Font>) -> Self {
        Pdf { w, h, fonts, back: [255.0; 3], images: Vec::new(), pages: Vec::new(), bookmarks: Vec::new() }
    }

    /// Keep a picture to draw, no bigger than it needs to be.
    pub fn image(&mut self, img: &image::DynamicImage, most: u32, quality: u8) -> (usize, f32, f32) {
        let (w, h, jpg) = packed(img, most, quality, self.back);
        self.images.push(Image { w, h, jpg, file: None });
        (self.images.len() - 1, w as f32, h as f32)
    }

    /// A picture file to draw, read later by [`Self::load`]. The same file is
    /// kept once.
    pub fn file(&mut self, path: &std::path::Path, (w, h): (u32, u32), most: u32) -> usize {
        if let Some((i, m)) = self.images.iter_mut().enumerate().find_map(|(i, x)| x.file.as_mut().filter(|f| f.0 == path).map(|f| (i, &mut f.1))) {
            *m = most.max(*m);
            return i;
        }
        self.images.push(Image { w, h, jpg: Vec::new(), file: Some((path.to_path_buf(), most)) });
        self.images.len() - 1
    }

    /// Read the picture files, several at a time. Returns those that can't
    /// be: they are left white.
    pub fn load(&mut self) -> Vec<usize> {
        let back = self.back;
        let todo: std::sync::Mutex<Vec<(usize, &mut Image)>> = std::sync::Mutex::new(self.images.iter_mut().enumerate().filter(|i| i.1.file.is_some()).collect());
        let bad = std::sync::Mutex::new(Vec::new());
        // big maps take much memory while they are read
        let hands = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 6);
        std::thread::scope(|s| {
            for _ in 0..hands {
                s.spawn(|| loop {
                    let next = todo.lock().unwrap().pop();
                    let Some((i, x)) = next else { break };
                    let Some((path, most)) = x.file.take() else { continue };
                    let img = image::ImageReader::open(&path).ok().and_then(|r| r.with_guessed_format().ok()).and_then(|r| r.decode().ok());
                    let img = img.unwrap_or_else(|| {
                        bad.lock().unwrap().push(i);
                        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(1, 1, image::Rgb([255; 3])))
                    });
                    (x.w, x.h, x.jpg) = packed(&img, most, 84, back);
                });
            }
        });
        let mut bad = bad.into_inner().unwrap();
        bad.sort();
        bad
    }


    pub fn put(&mut self, page: usize, what: &str) {
        self.pages[page].ops.push_str(what);
        self.pages[page].ops.push('\n');
    }

    pub fn rect(&mut self, p: usize, [x, y, w, h]: [f32; 4], c: Color) {
        let y = self.h - y - h;
        self.put(p, &format!("{:.3} {:.3} {:.3} rg {x:.2} {y:.2} {w:.2} {h:.2} re f", c[0], c[1], c[2]));
    }

    pub fn frame(&mut self, p: usize, [x, y, w, h]: [f32; 4], c: Color, thick: f32) {
        let y = self.h - y - h;
        self.put(p, &format!("{:.3} {:.3} {:.3} RG {thick:.2} w {x:.2} {y:.2} {w:.2} {h:.2} re S", c[0], c[1], c[2]));
    }

    pub fn line(&mut self, p: usize, a: [f32; 2], b: [f32; 2], c: Color, thick: f32) {
        let h = self.h;
        self.put(p, &format!("{:.3} {:.3} {:.3} RG {thick:.2} w {:.2} {:.2} m {:.2} {:.2} l S", c[0], c[1], c[2], a[0], h - a[1], b[0], h - b[1]));
    }

    /// A filled shape: a start, then lines (one point) or curves (three).
    pub fn shape(&mut self, p: usize, start: [f32; 2], parts: &[&[[f32; 2]]], c: Color) {
        let h = self.h;
        let mut s = format!("{:.3} {:.3} {:.3} rg {:.2} {:.2} m", c[0], c[1], c[2], start[0], h - start[1]);
        for part in parts {
            for q in *part {
                let _ = write!(s, " {:.2} {:.2}", q[0], h - q[1]);
            }
            s.push_str(if part.len() == 3 { " c" } else { " l" });
        }
        self.put(p, &(s + " f"));
    }

    pub fn picture(&mut self, p: usize, id: usize, [x, y, w, h]: [f32; 4]) {
        let y = self.h - y - h;
        self.put(p, &format!("q {w:.2} 0 0 {h:.2} {x:.2} {y:.2} cm /I{id} Do Q"));
    }

    /// Text with its baseline at `y`.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, p: usize, font: usize, size: f32, c: Color, x: f32, y: f32, text: &str) {
        let y = self.h - y;
        let f = &mut self.fonts[font];
        let em = f.face.units_per_em() as f32;
        let mut s = format!("BT /F{font} {size:.2} Tf {:.3} {:.3} {:.3} rg {x:.2} {y:.2} Td [<", c[0], c[1], c[2]);
        let mut last = None;
        for ch in text.chars() {
            let Some(g) = f.glyph(ch) else { continue };
            if let Some(k) = last.map(|l| f.kern(l, g)).filter(|k| *k != 0) {
                let _ = write!(s, "> {:.0} <", -k as f32 * 1000.0 / em);
            }
            let _ = write!(s, "{:04X}", g.0);
            f.used.entry(g.0).or_insert(ch);
            last = Some(g);
        }
        self.put(p, &(s + ">] TJ ET"));
    }

    /// Clicking there goes to a page.
    pub fn link(&mut self, p: usize, at: [f32; 4], page: usize, y: f32) {
        self.pages[p].links.push((at, page, y));
    }

    pub fn finish(&self, title: &str) -> Vec<u8> {
        let mut out: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut at: Vec<usize> = Vec::new();
        // numbers: 1 catalog, 2 pages, 3 info, 4 resources, 5 outline, then fonts (5 each), images, pages (2 each), links, bookmarks
        let fonts_at = 6;
        let images_at = fonts_at + self.fonts.len() * 5;
        let pages_at = images_at + self.images.len();
        let marks_at = pages_at + self.pages.len() * 2;
        let mut obj = |out: &mut Vec<u8>, dict: String, stream: Option<&[u8]>| {
            at.push(out.len());
            let _ = writeln!(out, "{} 0 obj", at.len());
            match stream {
                Some(s) => {
                    let _ = write!(out, "<<{dict}/Length {}>>\nstream\n", s.len());
                    out.extend(s);
                    out.extend(b"\nendstream");
                }
                None => out.extend(dict.bytes()),
            }
            out.extend(b"\nendobj\n");
        };
        obj(&mut out, "<</Type/Catalog/Pages 2 0 R/Outlines 5 0 R/PageMode/UseOutlines>>".into(), None);
        let kids: String = (0..self.pages.len()).map(|i| format!("{} 0 R ", pages_at + i * 2)).collect();
        obj(&mut out, format!("<</Type/Pages/Count {}/Kids[{kids}]/MediaBox[0 0 {} {}]/Resources 4 0 R>>", self.pages.len(), self.w, self.h), None);
        obj(&mut out, format!("<</Title{}/Producer(dnd-dm)>>", utf16(title)), None);
        let fonts: String = (0..self.fonts.len()).map(|i| format!("/F{i} {} 0 R", fonts_at + i * 5)).collect();
        let images: String = (0..self.images.len()).map(|i| format!("/I{i} {} 0 R", images_at + i)).collect();
        obj(&mut out, format!("<</Font<<{fonts}>>/XObject<<{images}>>>>"), None);
        // bookmarks: who is under whom
        let b = &self.bookmarks;
        let parent = |i: usize| (0..i).rev().find(|j| b[*j].depth < b[i].depth);
        let under = |p: Option<usize>| (0..b.len()).filter(|i| parent(*i) == p).collect::<Vec<_>>();
        let r = |i: usize| marks_at + i;
        let ends = |v: &[usize]| match (v.first(), v.last()) {
            (Some(a), Some(z)) => format!("/First {} 0 R/Last {} 0 R/Count {}", r(*a), r(*z), v.len()),
            _ => String::new(),
        };
        obj(&mut out, format!("<</Type/Outlines{}>>", ends(&under(None))), None);
        for (i, f) in self.fonts.iter().enumerate() {
            let n = fonts_at + i * 5;
            let em = f.face.units_per_em() as f32;
            let k = |v: i16| v as f32 * 1000.0 / em;
            let name = format!("AAAAA{}+Book{i}", (b'A' + i as u8) as char);
            obj(&mut out, format!("<</Type/Font/Subtype/Type0/BaseFont/{name}/Encoding/Identity-H/DescendantFonts[{} 0 R]/ToUnicode {} 0 R>>", n + 1, n + 4), None);
            let widths: String = f.used.keys().map(|g| format!("{g}[{:.0}]", f.face.glyph_hor_advance(GlyphId(*g)).unwrap_or(0) as f32 * 1000.0 / em)).collect();
            obj(&mut out, format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/{name}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {} 0 R/CIDToGIDMap/Identity/W[{widths}]>>", n + 2), None);
            let bb = f.face.global_bounding_box();
            obj(&mut out, format!("<</Type/FontDescriptor/FontName/{name}/Flags 4/FontBBox[{:.0} {:.0} {:.0} {:.0}]/ItalicAngle {:.0}/Ascent {:.0}/Descent {:.0}/CapHeight {:.0}/StemV 80/FontFile2 {} 0 R>>", k(bb.x_min), k(bb.y_min), k(bb.x_max), k(bb.y_max), f.face.italic_angle(), k(f.face.ascender()), k(f.face.descender()), k(f.face.capital_height().unwrap_or(f.face.ascender())), n + 3), None);
            let sub = f.subset();
            obj(&mut out, format!("/Filter/FlateDecode/Length1 {}", sub.len()), Some(&deflate(&sub)));
            let mut map = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /U def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
            for part in f.used.iter().collect::<Vec<_>>().chunks(100) {
                let _ = writeln!(map, "{} beginbfchar", part.len());
                for (g, c) in part {
                    let _ = write!(map, "<{g:04X}> <");
                    for u in c.encode_utf16(&mut [0; 2]) {
                        let _ = write!(map, "{u:04X}");
                    }
                    map.push_str(">\n");
                }
                map.push_str("endbfchar\n");
            }
            map.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
            obj(&mut out, "/Filter/FlateDecode".into(), Some(&deflate(map.as_bytes())));
        }
        for Image { w, h, jpg, .. } in &self.images {
            obj(&mut out, format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode"), Some(jpg));
        }
        let dest = |p: usize, y: f32| format!("[{} 0 R/XYZ 0 {:.1} null]", pages_at + p * 2, self.h - y);
        for (i, p) in self.pages.iter().enumerate() {
            let links: String = p.links.iter().map(|([x, y, w, h], to, ty)| format!("<</Type/Annot/Subtype/Link/Border[0 0 0]/Rect[{:.1} {:.1} {:.1} {:.1}]/Dest{}>>", x, self.h - y - h, x + w, self.h - y, dest(*to, *ty))).collect();
            obj(&mut out, format!("<</Type/Page/Parent 2 0 R/Contents {} 0 R/Annots[{links}]>>", pages_at + i * 2 + 1), None);
            obj(&mut out, "/Filter/FlateDecode".into(), Some(&deflate(p.ops.as_bytes())));
        }
        for (i, m) in b.iter().enumerate() {
            let up = parent(i);
            let same = under(up);
            let n = same.iter().position(|x| *x == i).unwrap_or(0);
            let near = |k: Option<&usize>, w: &str| k.map(|k| format!("/{w} {} 0 R", r(*k))).unwrap_or_default();
            obj(&mut out, format!("<</Title{}/Parent {} 0 R{}{}{}/Dest{}>>", utf16(&m.title), up.map_or(5, r), near(n.checked_sub(1).and_then(|k| same.get(k)), "Prev"), near(same.get(n + 1), "Next"), ends(&under(Some(i))).replace("/Count ", "/Count -"), dest(m.page, m.y)), None);
        }
        let xref = out.len();
        let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", at.len() + 1);
        for a in &at {
            let _ = writeln!(out, "{a:010} 00000 n ");
        }
        let _ = write!(out, "trailer\n<</Size {}/Root 1 0 R/Info 3 0 R>>\nstartxref\n{xref}\n%%EOF\n", at.len() + 1);
        out
    }
}
