use crate::version::GenRange;
use crate::xoroshiro::WorldgenRandom;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DecoratorKind {
    Dungeon,
    DeepDungeon,
    DesertWell,
    EndGateway,
    Geode,
}

impl DecoratorKind {
    pub const ALL: [DecoratorKind; 5] = [
        DecoratorKind::Dungeon,
        DecoratorKind::DeepDungeon,
        DecoratorKind::DesertWell,
        DecoratorKind::EndGateway,
        DecoratorKind::Geode,
    ];

    pub const fn feature(self) -> (i32, i32) {
        match self {
            DecoratorKind::Dungeon => (3, 2),
            DecoratorKind::DeepDungeon => (3, 3),
            DecoratorKind::DesertWell => (4, 2),
            DecoratorKind::EndGateway => (4, 0),
            DecoratorKind::Geode => (2, 2),
        }
    }

    pub fn bits(self, range: GenRange, height_known: bool) -> f64 {
        let p = match self {
            DecoratorKind::Dungeon => 10.0 / (256.0 * (range.top() + 1) as f64),
            DecoratorKind::DeepDungeon => 4.0 / (256.0 * (-1 - (range.min_y + 6) + 1) as f64),
            DecoratorKind::DesertWell => 1.0 / (1000.0 * 256.0),
            DecoratorKind::EndGateway => {
                let h = if height_known { 7.0 } else { 1.0 };
                1.0 / (700.0 * 256.0 * h)
            }
            DecoratorKind::Geode => {
                let origins = 4.0 / 3.0 * std::f64::consts::PI * GEODE_REACH_SQUARED.powf(1.5);
                let heights = (GEODE_TOP - (range.min_y + GEODE_ABOVE_BOTTOM) + 1).max(1);
                origins / (GEODE_RARITY as f64 * 256.0 * heights as f64)
            }
        };
        -p.log2()
    }

    pub const fn name(self) -> &'static str {
        match self {
            DecoratorKind::Dungeon => "dungeon",
            DecoratorKind::DeepDungeon => "deep dungeon",
            DecoratorKind::DesertWell => "desert well",
            DecoratorKind::EndGateway => "end gateway",
            DecoratorKind::Geode => "geode",
        }
    }
}

const DUNGEON_FAILED_DRAWS: usize = 2;

pub(crate) const GEODE_TOP: i32 = 30;
pub(crate) const GEODE_ABOVE_BOTTOM: i32 = 6;
const GEODE_RARITY: f32 = 24.0;
const GEODE_REACH_SQUARED: f64 = 20.0;

pub(crate) fn geode_centre(
    world_seed: i64,
    range: GenRange,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut WorldgenRandom,
) -> Option<[f64; 3]> {
    let lowest = range.min_y + GEODE_ABOVE_BOTTOM;
    if lowest > GEODE_TOP {
        return None;
    }
    let (step, index) = DecoratorKind::Geode.feature();
    let decoration = rand.set_decoration_seed(world_seed, chunk_x << 4, chunk_z << 4);
    rand.set_feature_seed(decoration, index, step);
    if !(rand.next_float() < 1.0f32 / GEODE_RARITY) {
        return None;
    }
    let x = (chunk_x << 4) + rand.next_int(16);
    let z = (chunk_z << 4) + rand.next_int(16);
    let y = rand.between(lowest, GEODE_TOP);
    let points = rand.between(3, 4);
    rand.next_double();
    rand.next_float();
    let mut sum = [0i32; 3];
    for _ in 0..points {
        for axis in &mut sum {
            *axis += rand.between(4, 6);
        }
        rand.between(1, 2);
    }
    let mean = sum.map(|s| s as f64 / points as f64);
    Some([x as f64 + mean[0], y as f64 + mean[1], z as f64 + mean[2]])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DecoratorObservation {
    pub kind: DecoratorKind,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub height_above_surface: Option<i32>,
}

impl DecoratorObservation {
    pub const fn chunk(&self) -> (i32, i32) {
        (self.x >> 4, self.z >> 4)
    }

    pub fn test(&self, world_seed: i64, range: GenRange, rand: &mut WorldgenRandom) -> bool {
        if self.kind == DecoratorKind::Geode {
            return self.test_geode(world_seed, range, rand);
        }
        let (cx, cz) = self.chunk();
        let decoration = rand.set_decoration_seed(world_seed, cx << 4, cz << 4);
        let (step, index) = self.kind.feature();
        rand.set_feature_seed(decoration, index, step);
        let (ox, oz) = (self.x & 15, self.z & 15);
        match self.kind {
            DecoratorKind::Dungeon | DecoratorKind::DeepDungeon => {
                let (count, lo, hi) = if self.kind == DecoratorKind::Dungeon {
                    (10, 0, range.top())
                } else {
                    (4, range.min_y + 6, -1)
                };
                for _ in 0..count {
                    let x = rand.next_int(16);
                    let z = rand.next_int(16);
                    let y = rand.between(lo, hi);
                    if x == ox && z == oz && y == self.y {
                        return true;
                    }
                    for _ in 0..DUNGEON_FAILED_DRAWS {
                        rand.next_int(2);
                    }
                }
                false
            }
            DecoratorKind::DesertWell => {
                rand.next_float() < 1.0f32 / 1000.0f32 && rand.next_int(16) == ox && rand.next_int(16) == oz
            }
            DecoratorKind::EndGateway => {
                if !(rand.next_float() < 1.0f32 / 700.0f32) {
                    return false;
                }
                if rand.next_int(16) != ox || rand.next_int(16) != oz {
                    return false;
                }
                let dy = rand.between(3, 9);
                self.height_above_surface.is_none_or(|h| h == dy)
            }
            DecoratorKind::Geode => false,
        }
    }

    fn test_geode(&self, world_seed: i64, range: GenRange, rand: &mut WorldgenRandom) -> bool {
        for chunk_x in (self.x - 11) >> 4..=(self.x + 1) >> 4 {
            for chunk_z in (self.z - 11) >> 4..=(self.z + 1) >> 4 {
                let Some(centre) = geode_centre(world_seed, range, chunk_x, chunk_z, rand) else {
                    continue;
                };
                let seen = [self.x, self.y, self.z];
                let off: f64 = centre.iter().zip(seen).map(|(c, s)| (c - s as f64).powi(2)).sum();
                if off <= GEODE_REACH_SQUARED {
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn same_geode(&self, other: &DecoratorObservation) -> bool {
        self.kind == DecoratorKind::Geode
            && other.kind == DecoratorKind::Geode
            && (self.x - other.x).abs() <= 9
            && (self.y - other.y).abs() <= 9
            && (self.z - other.z).abs() <= 9
    }

    pub fn bits(&self, range: GenRange) -> f64 {
        self.kind.bits(range, self.height_above_surface.is_some())
    }
}
