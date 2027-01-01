//! Colours for a 3D model. An STL has none, so they are kept in a file of
//! their own beside it (`goblin.paint` for `goblin.stl`), which holds the
//! model as it is drawn, made light enough for that, and a colour for each of
//! its triangles. The STL itself is never changed.

use crate::stl::{Mesh, Point};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub type Rgb = [u8; 3];

/// What isn't painted yet: bare grey resin.
pub const BARE: Rgb = [214, 208, 198];

/// As many triangles as are drawn; a model with more is made lighter first.
const MOST: usize = 120_000;
const MARK: &[u8; 8] = b"DNDPNT01";
const NONE: u32 = u32::MAX;

/// The paint file of an STL.
pub fn path_for(stl: &Path) -> PathBuf {
    stl.with_extension("paint")
}

/// How many ways a model's token faces: one picture for each.
pub const FACINGS: usize = 16;
/// The facing pictures sit in a square of this many a side.
pub const FACINGS_ACROSS: usize = 4;

/// The pictures of a painted model as a token, one for each way it faces
/// (`goblin.facings.png` for `goblin.stl`). The DM app makes them; the map
/// and the players' apps only ever see these, never the model.
pub fn facings_for(stl: &Path) -> PathBuf {
    stl.with_extension("facings.png")
}

/// Are the facing pictures missing, or older than the model or its paint?
pub fn facings_stale(stl: &Path) -> bool {
    let when = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    match when(&facings_for(stl)) {
        None => true,
        Some(made) => [when(stl), when(&path_for(stl))].into_iter().flatten().any(|t| t > made),
    }
}

/// A name for the facing pictures as they are now, so an app that has them
/// knows when they were made again: from the file's name and time.
pub fn facings_key(facings: &Path) -> Option<String> {
    let made = std::fs::metadata(facings).and_then(|m| m.modified()).ok()?;
    let nanos = made.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    // FNV-1a: the same everywhere, unlike the standard library's hasher
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in facings.to_string_lossy().bytes().chain(nanos.to_le_bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    Some(format!("{h:016x}"))
}

/// A model with a colour on each triangle.
#[derive(Debug, Clone, PartialEq)]
pub struct Painted {
    pub mesh: Mesh,
    pub colors: Vec<Rgb>,
    /// The way each triangle faces, a little smoothed over its neighbours so
    /// the grain of a surface isn't taken for an edge.
    normals: Vec<Point>,
    /// The triangles across its three edges ([`NONE`]: nothing there).
    beside: Vec<[u32; 3]>,
}

fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: Point) -> Point {
    let l = dot(a, a).sqrt();
    if l > 0.0 { a.map(|v| v / l) } else { a }
}
fn normal(t: &[Point; 3]) -> Point {
    let (u, v) = (sub(t[1], t[0]), sub(t[2], t[0]));
    unit([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]])
}

/// Cut triangles with long edges into smaller ones, so a brush can paint part
/// of a big flat face. An edge is cut the same way on both its sides.
fn split_long(tris: Vec<[Point; 3]>, longest: f32) -> Vec<[Point; 3]> {
    let mut out = Vec::with_capacity(tris.len());
    let mut todo = tris;
    let long = |a: Point, b: Point| dot(sub(a, b), sub(a, b)) > longest * longest;
    let half = |a: Point, b: Point| -> Point { std::array::from_fn(|i| (a[i] + b[i]) / 2.0) };
    while let Some(t) = todo.pop() {
        if out.len() + todo.len() > MOST * 3 {
            out.push(t);
            continue;
        }
        let cut = [long(t[0], t[1]), long(t[1], t[2]), long(t[2], t[0])];
        let first = match cut.iter().filter(|c| **c).count() {
            0 => {
                out.push(t);
                continue;
            }
            // turned so that the cut edge (or the first of two) comes first
            1 => cut.iter().position(|c| *c).unwrap_or(0),
            2 => (cut.iter().position(|c| !*c).unwrap_or(0) + 1) % 3,
            _ => 0,
        };
        let [a, b, c] = [t[first], t[(first + 1) % 3], t[(first + 2) % 3]];
        let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
        match cut.iter().filter(|c| **c).count() {
            1 => todo.extend([[a, ab, c], [ab, b, c]]),
            2 => todo.extend([[ab, b, bc], [a, ab, bc], [a, bc, c]]),
            _ => todo.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]),
        }
    }
    out
}

impl Painted {
    /// A bare model, ready to paint.
    pub fn new(mesh: &Mesh) -> Self {
        let light = mesh.simplified(MOST);
        let (lo, hi) = light.bounds();
        let across = dot(sub(hi, lo), sub(hi, lo)).sqrt();
        let mesh = Mesh { tris: split_long(light.tris, (across / 90.0).max(1e-6)) };
        let colors = vec![BARE; mesh.tris.len()];
        Self::with(mesh, colors)
    }

    fn with(mesh: Mesh, colors: Vec<Rgb>) -> Self {
        let mut corners: HashMap<[u32; 3], u32> = HashMap::new();
        let ids: Vec<[u32; 3]> = mesh
            .tris
            .iter()
            .map(|t| {
                t.map(|p| {
                    let n = corners.len() as u32;
                    // + 0.0: minus nothing is the same place as nothing
                    *corners.entry(p.map(|v| (v + 0.0).to_bits())).or_insert(n)
                })
            })
            .collect();
        let mut edges: HashMap<(u32, u32), (u32, u8)> = HashMap::new();
        let mut beside = vec![[NONE; 3]; ids.len()];
        for (i, t) in ids.iter().enumerate() {
            for e in 0..3 {
                let (a, b) = (t[e], t[(e + 1) % 3]);
                match edges.remove(&(a.min(b), a.max(b))) {
                    Some((j, f)) => {
                        beside[i][e] = j;
                        beside[j as usize][f as usize] = i as u32;
                    }
                    None => {
                        edges.insert((a.min(b), a.max(b)), (i as u32, e as u8));
                    }
                }
            }
        }
        let mut normals: Vec<Point> = mesh.tris.iter().map(normal).collect();
        for _ in 0..2 {
            normals = (0..normals.len())
                .map(|i| {
                    let mut n = normals[i];
                    for j in beside[i].iter().filter(|j| **j != NONE) {
                        let m = normals[*j as usize];
                        // not over an edge that is plainly one
                        if dot(m, normals[i]) > 0.75 {
                            n = std::array::from_fn(|a| n[a] + m[a]);
                        }
                    }
                    unit(n)
                })
                .collect();
        }
        Self { mesh, colors, normals, beside }
    }

    /// An STL as it was last painted, or bare.
    pub fn open(stl: &Path) -> Result<Self, String> {
        let paint = path_for(stl);
        match std::fs::read(&paint) {
            Ok(b) => Self::parse(&b).ok_or(format!("the paint file {} can't be read. Move it away to start with a bare model", paint.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::new(&Mesh::read(stl)?)),
            Err(e) => Err(format!("can't read {}: {e}", paint.display())),
        }
    }

    fn parse(b: &[u8]) -> Option<Self> {
        let body = b.strip_prefix(MARK)?;
        let n = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
        let body = &body[4..];
        if n == 0 || n.checked_mul(39)? != body.len() {
            return None;
        }
        let (shape, colors) = body.split_at(n * 36);
        let num = |i: usize| f32::from_le_bytes([shape[i], shape[i + 1], shape[i + 2], shape[i + 3]]);
        let tris: Vec<[Point; 3]> = (0..n).map(|t| std::array::from_fn(|c| std::array::from_fn(|a| num(t * 36 + c * 12 + a * 4)))).collect();
        if !tris.iter().flatten().flatten().all(|v| v.is_finite()) {
            return None;
        }
        let colors = (0..n).map(|i| [colors[i * 3], colors[i * 3 + 1], colors[i * 3 + 2]]).collect();
        Some(Self::with(Mesh { tris }, colors))
    }

    /// Save the paint beside the STL, whole or not at all.
    pub fn save(&self, stl: &Path) -> Result<(), String> {
        let n = self.mesh.tris.len();
        let mut b = Vec::with_capacity(12 + n * 39);
        b.extend(MARK);
        b.extend((n as u32).to_le_bytes());
        self.mesh.tris.iter().flatten().flatten().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend(self.colors.iter().flatten());
        let to = path_for(stl);
        let tmp = to.with_extension("paint.tmp");
        std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, &to)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("can't save the paint: {e}")
        })
    }

    /// The triangles a round brush at `at` touches. `on` is the one under its
    /// middle: what faces the other way (the back of a cloak) is left alone.
    pub fn dab(&self, on: u32, at: Point, radius: f32) -> Vec<u32> {
        let Some(facing) = self.normals.get(on as usize).copied() else { return Vec::new() };
        let mut out: Vec<u32> = (0..self.mesh.tris.len() as u32)
            .filter(|i| {
                let t = &self.mesh.tris[*i as usize];
                let mid: Point = std::array::from_fn(|a| (t[0][a] + t[1][a] + t[2][a]) / 3.0);
                let d = sub(mid, at);
                dot(d, d) <= radius * radius && dot(self.normals[*i as usize], facing) > -0.2
            })
            .collect();
        if !out.contains(&on) {
            out.push(on);
        }
        out
    }

    /// The area around a triangle: everything of its colour that is reached
    /// without crossing an edge sharper than `degrees`.
    pub fn area(&self, on: u32, degrees: f32) -> Vec<u32> {
        let Some(color) = self.colors.get(on as usize) else { return Vec::new() };
        let flat = degrees.to_radians().cos();
        let mut seen = vec![false; self.colors.len()];
        seen[on as usize] = true;
        let mut out = vec![on];
        let mut next = 0;
        while let Some(i) = out.get(next).copied() {
            next += 1;
            for j in self.beside[i as usize] {
                if j != NONE && !seen[j as usize] && self.colors[j as usize] == *color && dot(self.normals[i as usize], self.normals[j as usize]) >= flat {
                    seen[j as usize] = true;
                    out.push(j);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box `w` × 1 × 1.
    fn cube(w: f32) -> Mesh {
        let size = [w, 1.0, 1.0];
        let at = |i: usize| -> Point { std::array::from_fn(|a| if i >> a & 1 == 1 { size[a] } else { 0.0 }) };
        let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        Mesh { tris: faces.iter().flat_map(|f| [[at(f[0]), at(f[1]), at(f[2])], [at(f[0]), at(f[2]), at(f[3])]]).collect() }
    }
    fn find(p: &Painted, n: Point) -> u32 {
        p.mesh.tris.iter().position(|t| dot(normal(t), n) > 0.99).unwrap() as u32
    }

    #[test]
    fn a_fill_stops_at_edges_and_at_other_paint() {
        let p = Painted::new(&cube(4.0));
        assert!(p.mesh.tris.len() > 2_000, "big faces are cut up to paint on: {}", p.mesh.tris.len());
        assert!(p.beside.iter().flatten().all(|j| *j != NONE), "with no seams between the pieces");
        let top = find(&p, [0.0, 0.0, 1.0]);
        let face = p.area(top, 25.0);
        assert!(face.iter().all(|i| dot(normal(&p.mesh.tris[*i as usize]), [0.0, 0.0, 1.0]) > 0.99));
        let faces_up = p.mesh.tris.iter().filter(|t| dot(normal(t), [0.0, 0.0, 1.0]) > 0.99).count();
        assert_eq!(face.len(), faces_up, "the whole top, and only that");
        assert_eq!(p.area(top, 120.0).len(), p.mesh.tris.len(), "or all of it");
        // a line of paint across the top holds the fill back
        let mut p = p;
        for i in &face {
            if (1.9..2.1).contains(&p.mesh.tris[*i as usize][0][0]) {
                p.colors[*i as usize] = [1, 2, 3];
            }
        }
        let on = face.iter().copied().find(|i| p.mesh.tris[*i as usize][0][0] < 1.0).unwrap();
        assert!(p.area(on, 25.0).iter().all(|i| p.mesh.tris[*i as usize][0][0] < 2.1));
    }

    #[test]
    fn a_brush_paints_near_it_and_not_through_to_the_back() {
        let thin = Mesh { tris: cube(4.0).tris.iter().map(|t| t.map(|p| [p[0], p[1], p[2] * 0.02])).collect() };
        let p = Painted::new(&thin);
        let top = find(&p, [0.0, 0.0, 1.0]);
        let got = p.dab(top, [2.0, 0.5, 0.02], 0.3);
        assert!(got.len() > 10);
        for i in got.iter().filter(|i| **i != top) {
            let t = &p.mesh.tris[*i as usize];
            assert!((t[0][0] - 2.0).abs() < 0.4 && normal(t)[2] > 0.0);
        }
        assert!(p.dab(u32::MAX - 1, [0.0; 3], 1.0).is_empty());
    }

    #[test]
    fn paint_is_kept_beside_the_stl() {
        let dir = std::env::temp_dir().join(format!("dnd_paint_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stl = dir.join("goblin.stl");
        let mut b = vec![0u8; 80];
        let m = cube(1.0);
        b.extend((m.tris.len() as u32).to_le_bytes());
        for t in &m.tris {
            b.extend([0; 12]);
            t.iter().flatten().for_each(|v| b.extend(v.to_le_bytes()));
            b.extend([0; 2]);
        }
        std::fs::write(&stl, &b).unwrap();
        let mut p = Painted::open(&stl).unwrap();
        assert!(p.colors.iter().all(|c| *c == BARE));
        for i in p.area(0, 25.0) {
            p.colors[i as usize] = [200, 30, 40];
        }
        p.save(&stl).unwrap();
        assert_eq!(Painted::open(&stl).unwrap(), p);
        assert_eq!(std::fs::read(&stl).unwrap(), b, "the STL is as it was");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "nothing left lying about");
        // a damaged one is said to be, not painted over
        let whole = std::fs::read(path_for(&stl)).unwrap();
        for bad in [&whole[..whole.len() - 1], b"DNDPNT01", b"", b"DNDPNT01\xff\xff\xff\xff"] {
            std::fs::write(path_for(&stl), bad).unwrap();
            assert!(Painted::open(&stl).is_err());
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
