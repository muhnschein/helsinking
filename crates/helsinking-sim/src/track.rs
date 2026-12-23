use std::f32::consts::TAU;
use std::sync::Arc;

use glam::Vec2;

use crate::rng::Rng;
use crate::sea::{CalmGrid, Wave};

pub const SPACING: f32 = 4.0;
pub const GRID_CELLS: usize = 128;

const GRID_MARGIN: f32 = 60.0;
const LINE_CLEARANCE: f32 = 3.0;
const MARK_CLEARANCE: f32 = 2.6;
const SHORT_CUT: f32 = 0.03;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum TrackId {
    Kauppatori,
    Seurasaari,
    Suomenlinna,
    Harmaja,
}

impl TrackId {
    pub const ALL: [Self; 4] = [Self::Kauppatori, Self::Seurasaari, Self::Suomenlinna, Self::Harmaja];

    pub fn name(self) -> &'static str {
        match self {
            Self::Kauppatori => "Kauppatori",
            Self::Seurasaari => "Seurasaari",
            Self::Suomenlinna => "Suomenlinna",
            Self::Harmaja => "Harmaja",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    SummerDay,
    AutumnMorning,
    MidnightSun,
    WinterNight,
}

#[derive(Clone, Copy, Debug)]
pub struct ControlPoint {
    pub at: Vec2,
    pub half_width: f32,
    pub calm: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Along {
    pub percent: f32,
    pub lateral: f32,
}

#[derive(Clone, Debug)]
pub struct TrackPlan {
    pub id: TrackId,
    pub theme: Theme,
    pub laps: u8,
    pub points: Vec<ControlPoint>,
    pub waves: Vec<Wave>,
    pub islands: Vec<IslandPlan>,
    pub marks: Vec<(Along, MarkColour)>,
    pub ramps: Vec<RampPlan>,
    pub crate_rows: Vec<CrateRow>,
    pub ferries: Vec<Ferry>,
}

#[derive(Clone, Copy, Debug)]
pub struct IslandPlan {
    pub place: Along,
    pub radius: f32,
    pub height: f32,
    pub kind: IslandKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandKind {
    Rock,
    Wooded,
    IceFloe,
}

#[derive(Clone, Copy, Debug)]
pub struct RampPlan {
    pub place: Along,
    pub half_width: f32,
    pub length: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct CrateRow {
    pub percent: f32,
    pub count: u8,
    pub spread: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ferry {
    pub from: Vec2,
    pub to: Vec2,
    pub speed: f32,
    pub half_length: f32,
    pub half_beam: f32,
    pub wake: f32,
    pub pause: f32,
    pub head_start: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FerryPose {
    pub position: Vec2,
    pub heading: Vec2,
    pub under_way: f32,
}

impl Ferry {
    pub fn pose(&self, time: f32) -> FerryPose {
        const EASE_SECONDS: f32 = 6.0;
        let route = self.to - self.from;
        let crossing = route.length() / self.speed;
        let leg = crossing + self.pause;
        let clock = (time + self.head_start).rem_euclid(2.0 * leg);
        let returning = clock >= leg;
        let sailed = (clock % leg).min(crossing);
        let share = sailed / crossing;
        let direction = route / route.length();
        let under_way = (sailed.min(crossing - sailed) / EASE_SECONDS).clamp(0.0, 1.0);
        if returning {
            FerryPose { position: self.to - route * share, heading: -direction, under_way }
        } else {
            FerryPose { position: self.from + route * share, heading: direction, under_way }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub position: Vec2,
    pub tangent: Vec2,
    pub half_width: f32,
    pub calm: f32,
    pub curvature: f32,
    pub racing_line: f32,
}

impl Sample {
    pub fn right(&self) -> Vec2 {
        right_of(self.tangent)
    }
}

pub fn right_of(forward: Vec2) -> Vec2 {
    Vec2::new(-forward.y, forward.x)
}

#[derive(Clone, Debug)]
pub struct Island {
    pub centre: Vec2,
    pub radius: f32,
    pub outline: Vec<Vec2>,
    pub height: f32,
    pub kind: IslandKind,
    pub distance: f32,
    pub lateral: f32,
}

impl Island {
    pub fn push_out(&self, at: Vec2, clearance: f32) -> Option<Contact> {
        if at.distance_squared(self.centre) > (self.radius + clearance).powi(2) {
            return None;
        }
        let mut nearest = Contact { depth: f32::MAX, normal: Vec2::X };
        let mut inside = false;
        let mut previous = *self.outline.last()?;
        for &corner in &self.outline {
            let edge = corner - previous;
            let share = ((at - previous).dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
            let away = at - (previous + edge * share);
            if away.length() < nearest.depth {
                nearest = Contact {
                    depth: away.length(),
                    normal: away.try_normalize().unwrap_or((at - self.centre).normalize_or(Vec2::X)),
                };
            }
            let crosses = (corner.y > at.y) != (previous.y > at.y);
            if crosses && at.x < previous.x + edge.x * (at.y - previous.y) / edge.y {
                inside = !inside;
            }
            previous = corner;
        }
        if inside {
            return Some(Contact { depth: nearest.depth + clearance, normal: -nearest.normal });
        }
        (nearest.depth < clearance)
            .then_some(Contact { depth: clearance - nearest.depth, normal: nearest.normal })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub depth: f32,
    pub normal: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkColour {
    Red,
    Green,
}

impl MarkColour {
    pub fn passed_well(self, boat_lateral: f32, mark_lateral: f32) -> bool {
        match self {
            Self::Red => boat_lateral > mark_lateral,
            Self::Green => boat_lateral < mark_lateral,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub position: Vec2,
    pub colour: MarkColour,
    pub distance: f32,
    pub lateral: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub position: Vec2,
    pub forward: Vec2,
    pub half_width: f32,
    pub length: f32,
    pub height: f32,
    pub distance: f32,
    pub lateral: f32,
}

impl Ramp {
    pub fn climb(&self, at: Vec2) -> Option<f32> {
        let from_foot = at - self.position;
        let along = from_foot.dot(self.forward) / self.length;
        let across = from_foot.dot(right_of(self.forward));
        ((0.0..=1.0).contains(&along) && across.abs() <= self.half_width).then_some(along)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    pub index: usize,
    pub distance: f32,
    pub lateral: f32,
    pub half_width: f32,
    pub tangent: Vec2,
    pub right: Vec2,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub id: TrackId,
    pub mirrored: bool,
    pub theme: Theme,
    pub laps: u8,
    pub length: f32,
    pub spacing: f32,
    pub samples: Vec<Sample>,
    pub waves: Vec<Wave>,
    pub calm: Arc<CalmGrid>,
    pub islands: Vec<Island>,
    pub marks: Vec<Mark>,
    pub ramps: Vec<Ramp>,
    pub crates: Vec<Vec2>,
    pub ferries: Vec<Ferry>,
}

impl Track {
    pub fn build(mut plan: TrackPlan, mirrored: bool) -> Self {
        if mirrored {
            mirror(&mut plan);
        }
        let (mut samples, length) = sample_centreline(&plan.points);
        let spacing = length / samples.len() as f32;
        let place = |along: Along| {
            let distance = along.percent / 100.0 * length;
            let (centre, tangent) = point_at(&samples, spacing, distance);
            (distance, tangent, centre + right_of(tangent) * along.lateral)
        };

        let islands = plan
            .islands
            .iter()
            .enumerate()
            .map(|(i, island)| {
                let (distance, _, centre) = place(island.place);
                let (outline, radius) = blob(centre, island.radius, i as u64 + 1);
                Island {
                    centre,
                    radius,
                    outline,
                    height: island.height,
                    kind: island.kind,
                    distance,
                    lateral: island.place.lateral,
                }
            })
            .collect::<Vec<_>>();
        let marks = plan
            .marks
            .iter()
            .map(|&(along, colour)| {
                let (distance, _, position) = place(along);
                Mark { position, colour, distance, lateral: along.lateral }
            })
            .collect::<Vec<_>>();
        let ramps = plan
            .ramps
            .iter()
            .map(|ramp| {
                let (distance, forward, position) = place(ramp.place);
                Ramp {
                    position,
                    forward,
                    half_width: ramp.half_width,
                    length: ramp.length,
                    height: ramp.height,
                    distance,
                    lateral: ramp.place.lateral,
                }
            })
            .collect();
        let crates = plan
            .crate_rows
            .iter()
            .flat_map(|row| {
                let count = i32::from(row.count);
                (0..count).map(move |i| Along {
                    percent: row.percent,
                    lateral: (i as f32 - (count - 1) as f32 / 2.0) * row.spread,
                })
            })
            .map(|along| place(along).2)
            .collect();
        let calm = Arc::new(calm_grid(&samples));
        find_racing_line(&mut samples, spacing, &islands, &marks);

        Self {
            id: plan.id,
            mirrored,
            theme: plan.theme,
            laps: plan.laps,
            length,
            spacing,
            samples,
            waves: plan.waves,
            calm,
            islands,
            marks,
            ramps,
            crates,
            ferries: plan.ferries,
        }
    }

    pub fn point(&self, distance: f32) -> (Vec2, Vec2) {
        point_at(&self.samples, self.spacing, distance)
    }

    pub fn sample(&self, distance: f32) -> &Sample {
        &self.samples[self.index_at(distance)]
    }

    pub fn index_at(&self, distance: f32) -> usize {
        (distance.rem_euclid(self.length) / self.spacing) as usize % self.samples.len()
    }

    pub fn gap(&self, from: f32, to: f32) -> f32 {
        let half = self.length / 2.0;
        (to - from + half).rem_euclid(self.length) - half
    }

    pub fn project(&self, at: Vec2, near: usize) -> Projection {
        const REACH: usize = 6;
        let count = self.samples.len();
        let first = near + count - REACH;
        self.project_among(at, (0..=2 * REACH).map(|i| (first + i) % count))
    }

    pub fn project_anywhere(&self, at: Vec2) -> Projection {
        self.project_among(at, 0..self.samples.len())
    }

    fn project_among(&self, at: Vec2, segments: impl Iterator<Item = usize>) -> Projection {
        let count = self.samples.len();
        let share_along = |i: usize| {
            let start = self.samples[i].position;
            let edge = self.samples[(i + 1) % count].position - start;
            let share = ((at - start).dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
            (share, at.distance_squared(start + edge * share))
        };
        let (index, share, _) = segments
            .map(|i| {
                let (share, distance) = share_along(i);
                (i, share, distance)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .expect("a track has segments");
        let (here, next) = (&self.samples[index], &self.samples[(index + 1) % count]);
        let tangent = here.tangent.lerp(next.tangent, share).normalize_or(here.tangent);
        let right = right_of(tangent);
        Projection {
            index,
            distance: (index as f32 + share) * self.spacing,
            lateral: (at - here.position.lerp(next.position, share)).dot(right),
            half_width: here.half_width + (next.half_width - here.half_width) * share,
            tangent,
            right,
        }
    }
}

fn mirror(plan: &mut TrackPlan) {
    let flip = |v: &mut Vec2| v.x = -v.x;
    plan.points.iter_mut().for_each(|p| flip(&mut p.at));
    plan.waves.iter_mut().for_each(|w| flip(&mut w.dir));
    plan.islands.iter_mut().for_each(|i| i.place.lateral = -i.place.lateral);
    plan.ramps.iter_mut().for_each(|r| r.place.lateral = -r.place.lateral);
    for (along, colour) in &mut plan.marks {
        along.lateral = -along.lateral;
        *colour = match colour {
            MarkColour::Red => MarkColour::Green,
            MarkColour::Green => MarkColour::Red,
        };
    }
    for ferry in &mut plan.ferries {
        flip(&mut ferry.from);
        flip(&mut ferry.to);
    }
}

fn catmull_rom<T>(p: [T; 4], t: f32) -> T
where
    T: Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f32, Output = T>,
{
    let a = p[1] * 2.0;
    let b = p[2] - p[0];
    let c = p[0] * 2.0 - p[1] * 5.0 + p[2] * 4.0 - p[3];
    let d = p[1] * 3.0 - p[0] - p[2] * 3.0 + p[3];
    (a + b * t + c * (t * t) + d * (t * t * t)) * 0.5
}

fn sample_centreline(points: &[ControlPoint]) -> (Vec<Sample>, f32) {
    const STEPS: usize = 64;
    let count = points.len();
    let mut fine = Vec::with_capacity(count * STEPS + 1);
    for i in 0..count {
        let p = [0, 1, 2, 3].map(|k| points[(i + count + k - 1) % count]);
        for step in 0..STEPS {
            let t = step as f32 / STEPS as f32;
            fine.push((
                catmull_rom(p.map(|p| p.at), t),
                p[1].half_width + (p[2].half_width - p[1].half_width) * t,
                p[1].calm + (p[2].calm - p[1].calm) * t,
            ));
        }
    }
    fine.push(fine[0]);

    let mut travelled = vec![0.0f32];
    for pair in fine.windows(2) {
        travelled.push(travelled[travelled.len() - 1] + pair[0].0.distance(pair[1].0));
    }
    let length = travelled[travelled.len() - 1];
    let total = (length / SPACING).round() as usize;
    let mut segment = 0;
    let mut samples: Vec<Sample> = (0..total)
        .map(|i| {
            let wanted = i as f32 * length / total as f32;
            while travelled[segment + 1] < wanted {
                segment += 1;
            }
            let share = (wanted - travelled[segment]) / (travelled[segment + 1] - travelled[segment]);
            let (a, b) = (fine[segment], fine[segment + 1]);
            Sample {
                position: a.0.lerp(b.0, share),
                tangent: Vec2::ZERO,
                half_width: a.1 + (b.1 - a.1) * share,
                calm: a.2 + (b.2 - a.2) * share,
                curvature: 0.0,
                racing_line: 0.0,
            }
        })
        .collect();
    for i in 0..total {
        let ahead = samples[(i + 1) % total].position;
        let behind = samples[(i + total - 1) % total].position;
        samples[i].tangent = (ahead - behind).normalize();
    }
    let spacing = length / total as f32;
    for i in 0..total {
        let turned = samples[(i + total - 1) % total].tangent.angle_to(samples[(i + 1) % total].tangent);
        samples[i].curvature = turned / (2.0 * spacing);
    }
    (samples, length)
}

fn point_at(samples: &[Sample], spacing: f32, distance: f32) -> (Vec2, Vec2) {
    let place = distance.rem_euclid(spacing * samples.len() as f32) / spacing;
    let index = place as usize % samples.len();
    let next = (index + 1) % samples.len();
    let share = place.fract();
    (
        samples[index].position.lerp(samples[next].position, share),
        samples[index].tangent.lerp(samples[next].tangent, share).normalize(),
    )
}

fn blob(centre: Vec2, radius: f32, seed: u64) -> (Vec<Vec2>, f32) {
    const CORNERS: usize = 12;
    let mut rng = Rng::new(seed);
    let turn = rng.range(0.0, TAU);
    let mut widest = 0.0f32;
    let outline = (0..CORNERS)
        .map(|i| {
            let reach = radius * rng.range(0.85, 1.12);
            widest = widest.max(reach);
            centre + Vec2::from_angle(turn + i as f32 * TAU / CORNERS as f32) * reach
        })
        .collect();
    (outline, widest)
}

fn calm_grid(samples: &[Sample]) -> CalmGrid {
    let low = samples.iter().fold(Vec2::MAX, |low, s| low.min(s.position));
    let high = samples.iter().fold(Vec2::MIN, |high, s| high.max(s.position));
    let origin = low - GRID_MARGIN;
    let extent = high - low + 2.0 * GRID_MARGIN;
    let cell = extent.max_element() / (GRID_CELLS - 1) as f32;
    let values = (0..GRID_CELLS * GRID_CELLS)
        .map(|i| {
            let at = origin + Vec2::new((i % GRID_CELLS) as f32, (i / GRID_CELLS) as f32) * cell;
            let (mut total, mut weights) = (0.0, 0.0);
            for sample in samples {
                let weight = (at.distance_squared(sample.position) + 25.0).powi(-2);
                total += sample.calm * weight;
                weights += weight;
            }
            total / weights
        })
        .collect();
    CalmGrid { origin, cell, width: GRID_CELLS, depth: GRID_CELLS, values }
}

fn find_racing_line(samples: &mut [Sample], spacing: f32, islands: &[Island], marks: &[Mark]) {
    const ROUNDS: usize = 1500;
    let count = samples.len();
    let mut limits: Vec<(f32, f32)> =
        samples.iter().map(|s| (LINE_CLEARANCE - s.half_width, s.half_width - LINE_CLEARANCE)).collect();
    let index_near = |distance: f32, offset: i32| {
        ((distance / spacing).round() as i32 + offset).rem_euclid(count as i32) as usize
    };
    for island in islands {
        let reach = ((island.radius + 2.0) / spacing).ceil() as i32;
        let half_width = samples[index_near(island.distance, 0)].half_width;
        let pass_right = half_width - island.lateral > half_width + island.lateral;
        let keep = island.radius + LINE_CLEARANCE;
        for offset in -reach..=reach {
            let limit = &mut limits[index_near(island.distance, offset)];
            if pass_right {
                limit.0 = limit.0.max(island.lateral + keep).min(limit.1);
            } else {
                limit.1 = limit.1.min(island.lateral - keep).max(limit.0);
            }
        }
    }
    for mark in marks {
        for offset in -1..=1 {
            let limit = &mut limits[index_near(mark.distance, offset)];
            match mark.colour {
                MarkColour::Red => {
                    limit.0 = limit.0.max(mark.lateral + MARK_CLEARANCE).min(limit.1);
                }
                MarkColour::Green => {
                    limit.1 = limit.1.min(mark.lateral - MARK_CLEARANCE).max(limit.0);
                }
            }
        }
    }
    let mut line: Vec<f32> = limits.iter().map(|l| 0.0f32.clamp(l.0, l.1)).collect();
    let point = |line: &[f32], i: usize| samples[i].position + samples[i].right() * line[i];
    for _ in 0..ROUNDS {
        for i in 0..count {
            let around = |step: usize| {
                let middle =
                    point(&line, (i + step) % count).midpoint(point(&line, (i + count - step) % count));
                (middle - samples[i].position).dot(samples[i].right())
            };
            let gentlest = (4.0 * around(1) - around(2)) / 3.0;
            let smooth = gentlest + SHORT_CUT * (around(1) - gentlest);
            line[i] = (line[i] + 0.7 * (smooth - line[i])).clamp(limits[i].0, limits[i].1);
        }
    }
    for (sample, lateral) in samples.iter_mut().zip(line) {
        sample.racing_line = lateral;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracks;

    fn everywhere(check: impl Fn(&Track)) {
        for id in TrackId::ALL {
            for mirrored in [false, true] {
                check(&Track::build(tracks::plan(id), mirrored));
            }
        }
    }

    #[test]
    fn shores_never_fold_over_themselves() {
        everywhere(|track| {
            for (i, s) in track.samples.iter().enumerate() {
                let folded = s.curvature.abs() * s.half_width;
                let percent = i as f32 / track.samples.len() as f32 * 100.0;
                assert!(folded < 0.85, "{:?} at {percent:.0} %: {folded}", track.id);
            }
        });
    }

    #[test]
    fn neighbouring_channels_keep_land_between_them() {
        everywhere(|track| {
            for (i, a) in track.samples.iter().enumerate() {
                for b in &track.samples[i..] {
                    let along =
                        track.gap(i as f32 * track.spacing, track.project_anywhere(b.position).distance);
                    if along.abs() > 90.0 {
                        let apart = a.position.distance(b.position);
                        assert!(
                            apart > a.half_width + b.half_width + 6.0,
                            "{:?} at {}",
                            track.id,
                            a.position
                        );
                    }
                }
            }
        });
    }

    #[test]
    fn projection_finds_its_way_back() {
        everywhere(|track| {
            for step in 0..200 {
                let distance = track.length * step as f32 / 200.0;
                let (centre, tangent) = track.point(distance);
                let place = track.project_anywhere(centre + right_of(tangent) * 4.0);
                assert!(track.gap(distance, place.distance).abs() < 1.0);
                assert!((place.lateral - 4.0).abs() < 0.3, "{}", place.lateral);
            }
        });
    }

    #[test]
    fn racing_line_keeps_clear_of_islands_and_passes_marks_well() {
        everywhere(|track| {
            for sample in &track.samples {
                let at = sample.position + sample.right() * sample.racing_line;
                assert!(sample.racing_line.abs() < sample.half_width - 1.5);
                assert!(track.islands.iter().all(|i| i.push_out(at, 1.5).is_none()), "{:?} {at}", track.id);
            }
            for mark in &track.marks {
                let line = track.sample(mark.distance).racing_line;
                assert!(mark.colour.passed_well(line, mark.lateral), "{:?} {mark:?}", track.id);
            }
        });
    }

    #[test]
    fn a_mirrored_track_is_the_same_race_turned_around() {
        for id in TrackId::ALL {
            let [plain, mirrored] = [false, true].map(|m| Track::build(tracks::plan(id), m));
            assert!((plain.length - mirrored.length).abs() < 0.1);
            for (a, b) in plain.samples.iter().zip(&mirrored.samples) {
                assert!(a.position.distance(b.position * Vec2::new(-1.0, 1.0)) < 0.01);
                assert!((a.curvature + b.curvature).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn island_pushes_out_from_inside_and_edge_only() {
        let (outline, radius) = blob(Vec2::new(10.0, 5.0), 4.0, 1);
        let island = Island {
            centre: Vec2::new(10.0, 5.0),
            radius,
            outline,
            height: 1.0,
            kind: IslandKind::Rock,
            distance: 0.0,
            lateral: 0.0,
        };
        for start in [Vec2::new(11.0, 5.5), Vec2::new(14.0, 5.0), Vec2::new(10.0, 1.2)] {
            let contact = island.push_out(start, 1.0).expect("touching");
            let freed = start + contact.normal * (contact.depth + 0.01);
            assert!(island.push_out(freed, 1.0).is_none_or(|c| c.depth < 0.3), "{start} -> {freed}");
        }
        assert!(island.push_out(Vec2::new(20.0, 5.0), 1.0).is_none());
    }

    #[test]
    fn a_ferry_sails_there_and_back_without_jumping() {
        let ferry = tracks::plan(TrackId::Suomenlinna).ferries[0];
        let step = 1.0 / 60.0;
        for i in 0..10_000 {
            let (now, next) = (ferry.pose(i as f32 * step), ferry.pose((i + 1) as f32 * step));
            assert!(now.position.distance(next.position) <= ferry.speed * step * 1.1);
        }
    }
}
