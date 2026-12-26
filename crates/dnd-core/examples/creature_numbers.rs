//! Works out the numbers in `creature_numbers::TABLE` and the weights of its
//! estimate from the SRD creatures in `content/`:
//! `cargo run -p dnd-core --example creature_numbers`

use dnd_core::creature_numbers::{cr_place, measure, places, CRS};
use dnd_core::Library;

const N: usize = 34;

/// Each place's average, smoothed over its neighbours by how many creatures
/// they have (a straight line through them), and never going down.
fn smooth(points: &[(usize, f64)], wide: f64) -> Vec<f64> {
    let mut v: Vec<f64> = (0..N)
        .map(|at| {
            // the fewer creatures near, the wider it looks
            let mut w = wide;
            loop {
                let k = |p: usize| (-((p as f64 - at as f64) / w).powi(2) / 2.0).exp();
                let total: f64 = points.iter().map(|(p, _)| k(*p)).sum();
                if total < 8.0 && w < 8.0 {
                    w *= 1.2;
                    continue;
                }
                let (mx, my) = points.iter().fold((0.0, 0.0), |a, (p, y)| (a.0 + k(*p) * *p as f64 / total, a.1 + k(*p) * y / total));
                let (sxy, sxx) = points.iter().fold((0.0, 0.0), |a, (p, y)| (a.0 + k(*p) * (*p as f64 - mx) * (y - my), a.1 + k(*p) * (*p as f64 - mx).powi(2)));
                return my + sxy / sxx.max(1e-9) * (at as f64 - mx);
            }
        })
        .collect();
    for i in 1..N {
        v[i] = v[i].max(v[i - 1]);
    }
    v
}

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let lib = Library::load_packs(&[dir]);
    let all: Vec<_> = lib.creatures.values().map(|c| (c, cr_place(&c.cr), measure(c, &lib))).collect();
    if std::env::args().any(|a| a == "list") {
        for (c, p, n) in &all {
            println!("{:>4} {:32} ac {:2} hp {:3} hit {:2} dmg {:3} dc {:2}", CRS[*p], c.name, n.ac, n.hp, n.to_hit, n.damage, n.save_dc);
        }
    }
    let of = |f: &dyn Fn(&(&dnd_core::Creature, usize, dnd_core::creature_numbers::Numbers)) -> Option<f64>| -> Vec<(usize, f64)> { all.iter().filter_map(|a| f(a).map(|v| (a.1, v))).collect() };
    let ac = smooth(&of(&|a| Some(a.2.ac as f64)), 1.5);
    // hit points and damage grow by a share, so they are smoothed as such
    let exp = |v: Vec<f64>| v.into_iter().map(f64::exp).collect::<Vec<_>>();
    let hp = exp(smooth(&of(&|a| Some((a.2.hp.max(1) as f64).ln())), 1.2));
    let dmg = exp(smooth(&of(&|a| (a.2.damage > 0).then(|| (a.2.damage as f64).ln())), 1.2));
    let hit = smooth(&of(&|a| (a.2.to_hit > 0).then_some(a.2.to_hit as f64)), 1.5);
    let dc = smooth(&of(&|a| (a.2.save_dc > 0).then_some(a.2.save_dc as f64)), 1.5);
    println!("const TABLE: [(i32, i32, i32, i32, i32); 34] = [");
    for i in 0..N {
        println!("    ({}, {}, {}, {}, {}), // {}", ac[i].round(), hp[i].round(), hit[i].round(), dmg[i].round(), dc[i].round(), CRS[i]);
    }
    println!("];");
    // how much each number says: the shares (adding up to 1) that put the most
    // creatures near their own rating, with the table as it is in the library
    let rows: Vec<([f64; 4], f64)> = all.iter().filter(|a| a.2.damage > 0).map(|(c, p, n)| (places(c, *n), *p as f64)).collect();
    let mut best = (f64::MAX, [0.0; 4]);
    for h in 0..=50 {
        for a in 0..=50 - h {
            for d in 0..=50 - h - a {
                let w = [h, a, d, 50 - h - a - d].map(|n| f64::from(n) / 50.0);
                let off: f64 = rows.iter().map(|(x, y)| ((0..4).map(|k| w[k] * x[k]).sum::<f64>() - y).powi(2)).sum();
                if off < best.0 {
                    best = (off, w);
                }
            }
        }
    }
    let w = best.1;
    let within = |n: f64| rows.iter().filter(|(x, y)| ((0..4).map(|k| w[k] * x[k]).sum::<f64>().round() - y).abs() <= n).count() * 100 / rows.len();
    println!("const WEIGHTS: [f64; 4] = {w:?}; // same {}%, within 1 {}%, within 2 {}%", within(0.0), within(1.0), within(2.0));
}
