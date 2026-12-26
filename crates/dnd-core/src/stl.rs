//! 3D models of characters and creatures: STL files, the kind made for
//! printing miniatures, kept as they are beside what they are of. Both ways
//! an STL can be written (binary and text) are read here.

use crate::model::{Character, Model3d};
use crate::World;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The folder in the characters folder that holds their models.
pub const FOLDER: &str = "models";
pub const MAX_BYTES: u64 = 400 * 1024 * 1024;

pub type Point = [f32; 3];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub tris: Vec<[Point; 3]>,
}

pub fn is_stl(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("stl"))
}

impl Mesh {
    pub fn read(path: &Path) -> Result<Self, String> {
        let no = |e: std::io::Error| format!("can't read {}: {e}", path.display());
        if std::fs::metadata(path).map_err(no)?.len() > MAX_BYTES {
            return Err(format!("that model is over {} MB", MAX_BYTES / 1024 / 1024));
        }
        Self::parse(&std::fs::read(path).map_err(no)?)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        // a binary file says how many triangles it has, so its length gives it
        // away; its first words may well be "solid", as a text file's are
        let says = bytes.get(80..84).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        let whole = says.is_some_and(|n| n > 0 && n.checked_mul(50).and_then(|n| n.checked_add(84)).is_some_and(|n| n <= bytes.len()));
        let text = bytes.trim_ascii_start().starts_with(b"solid");
        let exact = whole && says.is_some_and(|n| n * 50 + 84 == bytes.len());
        let tris = if exact || (whole && !text) {
            Self::binary(&bytes[84..84 + says.unwrap_or(0) * 50])
        } else if text {
            Self::text(bytes)?
        } else if bytes.len() > 84 && says.is_some_and(|n| n > 0) {
            return Err("that STL file is cut short, or isn't one".into());
        } else {
            return Err("that isn't an STL file".into());
        };
        // a broken number would spoil the size of the whole model
        let tris: Vec<_> = tris.into_iter().filter(|t| t.iter().flatten().all(|v| v.is_finite() && v.abs() < 1e9)).collect();
        if tris.is_empty() {
            return Err("that STL file has no shape in it".into());
        }
        Ok(Self { tris })
    }

    fn binary(bytes: &[u8]) -> Vec<[Point; 3]> {
        let num = |t: &[u8], i: usize| f32::from_le_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]]);
        // each: a normal (worked out again when drawn), three corners, two spare bytes
        bytes.chunks_exact(50).map(|t| std::array::from_fn(|c| std::array::from_fn(|a| num(t, 12 + c * 12 + a * 4)))).collect()
    }

    fn text(bytes: &[u8]) -> Result<Vec<[Point; 3]>, String> {
        let text = String::from_utf8_lossy(bytes);
        let mut words = text.split_ascii_whitespace();
        let mut corners: Vec<Point> = Vec::new();
        while let Some(w) = words.next() {
            if w.eq_ignore_ascii_case("vertex") {
                let mut p = [0.0; 3];
                for v in &mut p {
                    *v = words.next().and_then(|n| n.parse().ok()).ok_or("that STL file has a corner that can't be read")?;
                }
                corners.push(p);
            }
        }
        Ok(corners.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect())
    }

    /// The lowest and highest corner of the box around it.
    pub fn bounds(&self) -> (Point, Point) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in self.tris.iter().flatten() {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        (lo, hi)
    }

    /// The same shape in at most `most` triangles, for drawing: corners near
    /// each other become one. Miniatures for printing often have millions.
    pub fn simplified(&self, most: usize) -> Mesh {
        if self.tris.len() <= most {
            return self.clone();
        }
        let (lo, hi) = self.bounds();
        let side = (0..3).map(|a| hi[a] - lo[a]).fold(1e-6, f32::max);
        let mut cells = 320.0f32;
        loop {
            let key = |p: &Point| -> [u16; 3] { std::array::from_fn(|a| ((p[a] - lo[a]) / side * cells) as u16) };
            let mut sums: HashMap<[u16; 3], ([f64; 3], u32)> = HashMap::new();
            for p in self.tris.iter().flatten() {
                let s = sums.entry(key(p)).or_default();
                for a in 0..3 {
                    s.0[a] += f64::from(p[a]);
                }
                s.1 += 1;
            }
            let mid = |k: &[u16; 3]| -> Point {
                let (s, n) = sums[k];
                std::array::from_fn(|a| (s[a] / f64::from(n)) as f32)
            };
            let tris: Vec<[Point; 3]> = self
                .tris
                .iter()
                .map(|t| [key(&t[0]), key(&t[1]), key(&t[2])])
                .filter(|k| k[0] != k[1] && k[1] != k[2] && k[0] != k[2])
                .map(|k| [mid(&k[0]), mid(&k[1]), mid(&k[2])])
                .collect();
            if tris.len() <= most || cells < 8.0 {
                return Mesh { tris };
            }
            cells *= 0.75;
        }
    }
}

impl Model3d {
    /// Its file in `dir`: a file name and nothing else, never out of there.
    pub fn path(&self, dir: &Path) -> Option<PathBuf> {
        let name = Path::new(&self.file);
        let plain = name.file_name() == Some(name.as_os_str()) && !self.file.contains([':', '/', '\\']);
        (!self.file.is_empty() && plain).then(|| dir.join(name))
    }
}

/// Copy an STL into `dir` under a free name (`<stem>.stl`, `<stem>_2.stl`),
/// once it is known to be one. Nothing there is ever written over.
pub fn import(from: &Path, dir: &Path, stem: &str) -> Result<Model3d, String> {
    Mesh::read(from)?;
    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let file = (1..).map(|n| if n == 1 { format!("{stem}.stl") } else { format!("{stem}_{n}.stl") }).find(|f| !dir.join(f).exists() && !crate::paint::path_for(&dir.join(f)).exists()).unwrap_or_default();
    let to = dir.join(&file);
    if let Err(e) = std::fs::copy(from, &to) {
        // half a file is no use (the disk may be full)
        let _ = std::fs::remove_file(&to);
        return Err(format!("can't copy the model: {e}"));
    }
    Ok(Model3d { file, ..Default::default() })
}

impl World {
    /// Where characters' models are, beside their photos.
    pub fn models_dir(&self) -> Option<PathBuf> {
        Some(self.portraits_dir.as_ref()?.with_file_name(FOLDER))
    }
    pub fn model_path(&self, ch: &Character) -> Option<PathBuf> {
        ch.model.path(&self.models_dir()?)
    }
    /// Give a character this model. One it had stays in the folder.
    pub fn set_model(&mut self, id: &str, from: &Path) -> Result<(), String> {
        self.character_anywhere(id).ok_or("no such character")?;
        let dir = self.models_dir().ok_or("this DM app keeps no character models")?;
        let model = import(from, &dir, id)?;
        if let Some(ch) = self.character_anywhere_mut(id) {
            ch.model = model;
        }
        self.touch();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binary(head: &[u8], tris: &[[Point; 3]]) -> Vec<u8> {
        let mut b = head.to_vec();
        b.resize(80, 0);
        b.extend((tris.len() as u32).to_le_bytes());
        for t in tris {
            b.extend([0; 12]);
            t.iter().flatten().for_each(|v| b.extend(v.to_le_bytes()));
            b.extend([0; 2]);
        }
        b
    }
    const TRI: [Point; 3] = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 20.5]];

    #[test]
    fn both_kinds_are_read_and_anything_else_is_refused() {
        let want = Mesh { tris: vec![TRI] };
        assert_eq!(Mesh::parse(&binary(b"made by", &[TRI])).unwrap(), want);
        assert_eq!(Mesh::parse(&binary(b"solid but binary", &[TRI])).unwrap(), want, "the first word lies");
        let text = b"solid x\n facet normal 0 1 0\n  outer loop\n   vertex 0 0 0\n   vertex 1e1 0 0\n   vertex 0 0 20.5\n  endloop\n endfacet\nendsolid x\n";
        assert_eq!(Mesh::parse(text).unwrap(), want);
        assert_eq!(want.bounds(), ([0.0; 3], [10.0, 0.0, 20.5]));
        let whole = binary(b"", &[TRI, TRI]);
        for bad in [&b""[..], b"PK\x03\x04", b"solid nothing\nendsolid", b"solid x vertex 1 two 3", &whole[..120], &[0xff; 200]] {
            assert!(Mesh::parse(bad).is_err(), "{bad:?}");
        }
        let odd = [[f32::NAN, 0.0, 0.0], TRI[1], TRI[2]];
        assert_eq!(Mesh::parse(&binary(b"", &[odd, TRI])).unwrap(), want, "a broken triangle is left out");
    }

    #[test]
    fn a_big_model_is_made_lighter_and_keeps_its_size() {
        // a bumpy sheet of 2 × 200 × 200 triangles
        let at = |x: usize, y: usize| [x as f32, y as f32, ((x * y) as f32 * 0.01).sin() * 5.0];
        let mut m = Mesh::default();
        for x in 0..200 {
            for y in 0..200 {
                m.tris.push([at(x, y), at(x + 1, y), at(x, y + 1)]);
                m.tris.push([at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)]);
            }
        }
        let s = m.simplified(10_000);
        assert!(s.tris.len() <= 10_000 && s.tris.len() > 1_000, "{}", s.tris.len());
        let (a, b) = (m.bounds(), s.bounds());
        assert!((0..2).all(|i| (a.0[i] - b.0[i]).abs() < 6.0 && (a.1[i] - b.1[i]).abs() < 6.0));
        assert_eq!(s.simplified(10_000), s);
    }

    #[test]
    fn a_character_keeps_its_model_and_a_new_one_never_writes_over_it() {
        let dir = std::env::temp_dir().join(format!("dnd_models_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let from = dir.join("Elf Wizard.STL");
        std::fs::write(&from, binary(b"", &[TRI])).unwrap();
        assert!(is_stl(&from));
        let mut w = World::new(Vec::new());
        w.campaign.characters.push(Character::new("thia", "Thia"));
        assert!(w.set_model("thia", &from).is_err(), "nowhere to keep it");
        w.portraits_dir = Some(dir.join("characters").join("portraits"));
        for file in ["thia.stl", "thia_2.stl"] {
            w.set_model("thia", &from).unwrap();
            let ch = w.campaign.character("thia").unwrap();
            assert_eq!(ch.model.file, file);
            assert!(w.model_path(ch).unwrap().is_file());
        }
        std::fs::write(&from, "not a model").unwrap();
        assert!(w.set_model("thia", &from).is_err());
        assert_eq!(w.campaign.character("thia").unwrap().model.file, "thia_2.stl");
        for name in ["", "..", "../x.stl", "a\\b.stl", "C:x.stl"] {
            assert_eq!(Model3d { file: name.into(), ..Default::default() }.path(&dir), None, "{name}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
