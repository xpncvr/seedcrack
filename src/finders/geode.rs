use std::collections::HashSet;

use crate::decorator::{DecoratorKind, DecoratorObservation, GEODE_ABOVE_BOTTOM, GEODE_TOP};
use crate::world::{Cuboid, Found, Observation, World};

const REACH: i32 = 24;
const MIN_CALCITE: usize = 90;
const MAX_EXTENT: i32 = 26;
const RADII: std::ops::RangeInclusive<f64> = 3.5..=10.0;
const MAX_SPREAD: f64 = 1.7;

pub fn find(world: &dyn World, chunk_x: i32, chunk_z: i32, out: &mut Vec<Found>) {
    let (bx, bz) = (chunk_x << 4, chunk_z << 4);
    let (lo, hi) = (world.min_y(), world.max_y().min(GEODE_TOP + REACH));
    let mut seen = HashSet::new();
    for y in lo..hi {
        for x in bx..bx + 16 {
            for z in bz..bz + 16 {
                if !is_amethyst(world.block(x, y, z)) || seen.contains(&[x, y, z]) {
                    continue;
                }
                let geode = flood(world, [x, y, z], (bx, bz), (lo, hi), &mut seen);
                let Some([cx, cy, cz]) = geode.centre() else {
                    continue;
                };
                if cx >> 4 != chunk_x || cz >> 4 != chunk_z {
                    continue;
                }
                if !(lo + GEODE_ABOVE_BOTTOM..=GEODE_TOP + 10).contains(&cy) {
                    continue;
                }
                out.push(Found {
                    observation: Observation::Decorator(DecoratorObservation {
                        kind: DecoratorKind::Geode,
                        x: cx,
                        y: cy,
                        z: cz,
                        height_above_surface: None,
                    }),
                    boxes: vec![Cuboid::new(geode.min, geode.max.map(|v| v + 1))],
                    color: 0,
                });
            }
        }
    }
}

fn is_amethyst(block: &str) -> bool {
    matches!(block, "amethyst_block" | "budding_amethyst")
}

struct Geode {
    calcite: Vec<[i32; 3]>,
    min: [i32; 3],
    max: [i32; 3],
}

fn flood(
    world: &dyn World,
    start: [i32; 3],
    (bx, bz): (i32, i32),
    (lo, hi): (i32, i32),
    seen: &mut HashSet<[i32; 3]>,
) -> Geode {
    let mut geode = Geode { calcite: Vec::new(), min: start, max: start };
    let mut open = vec![start];
    seen.insert(start);
    while let Some(at) = open.pop() {
        for i in 0..3 {
            geode.min[i] = geode.min[i].min(at[i]);
            geode.max[i] = geode.max[i].max(at[i]);
        }
        if world.block(at[0], at[1], at[2]) == "calcite" {
            geode.calcite.push(at);
        }
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let [x, y, z] = [at[0] + dx, at[1] + dy, at[2] + dz];
                    let inside = (bx - 16..bx + 32).contains(&x) && (bz - 16..bz + 32).contains(&z) && (lo..hi).contains(&y);
                    if !inside || seen.contains(&[x, y, z]) {
                        continue;
                    }
                    let block = world.block(x, y, z);
                    if is_amethyst(block) || matches!(block, "calcite" | "smooth_basalt") {
                        seen.insert([x, y, z]);
                        open.push([x, y, z]);
                    }
                }
            }
        }
    }
    geode
}

impl Geode {
    fn centre(&self) -> Option<[i32; 3]> {
        if self.calcite.len() < MIN_CALCITE {
            return None;
        }
        for i in 0..3 {
            let (min, max) = self.calcite.iter().fold((i32::MAX, i32::MIN), |(lo, hi), c| (lo.min(c[i]), hi.max(c[i])));
            if max - min > MAX_EXTENT {
                return None;
            }
        }
        let base = self.calcite[0];
        let points: Vec<[f64; 3]> =
            self.calcite.iter().map(|c| std::array::from_fn(|i| (c[i] - base[i]) as f64)).collect();
        let (centre, radius) = fit_sphere(&points)?;
        if !RADII.contains(&radius) {
            return None;
        }
        let spread = points
            .iter()
            .map(|p| {
                let d: f64 = (0..3).map(|i| (p[i] - centre[i]).powi(2)).sum();
                (d.sqrt() - radius).powi(2)
            })
            .sum::<f64>()
            / points.len() as f64;
        if spread.sqrt() > MAX_SPREAD {
            return None;
        }
        Some(std::array::from_fn(|i| base[i] + centre[i].round() as i32))
    }
}

fn fit_sphere(points: &[[f64; 3]]) -> Option<([f64; 3], f64)> {
    let mut m = [[0.0f64; 5]; 4];
    for p in points {
        let row = [2.0 * p[0], 2.0 * p[1], 2.0 * p[2], 1.0];
        let square: f64 = p.iter().map(|v| v * v).sum();
        for r in 0..4 {
            for c in 0..4 {
                m[r][c] += row[r] * row[c];
            }
            m[r][4] += row[r] * square;
        }
    }
    for c in 0..4 {
        let pivot = (c..4).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))?;
        m.swap(c, pivot);
        if m[c][c].abs() < 1e-9 {
            return None;
        }
        let top = m[c];
        for (r, row) in m.iter_mut().enumerate() {
            if r == c {
                continue;
            }
            let f = row[c] / top[c];
            for (v, t) in row.iter_mut().zip(top) {
                *v -= f * t;
            }
        }
    }
    let solved: [f64; 4] = std::array::from_fn(|i| m[i][4] / m[i][i]);
    let centre = [solved[0], solved[1], solved[2]];
    let square = solved[3] + centre.iter().map(|v| v * v).sum::<f64>();
    (square > 0.0).then(|| (centre, square.sqrt()))
}
