use glam::Vec2;

use crate::sea::Wave;
use crate::track::{
    Along, ControlPoint, CrateRow, Ferry, IslandKind, IslandPlan, MarkColour, RampPlan, Theme, TrackId,
    TrackPlan,
};
use IslandKind::{IceFloe, Rock, Wooded};
use MarkColour::{Green, Red};

pub fn plan(id: TrackId) -> TrackPlan {
    match id {
        TrackId::Kauppatori => kauppatori(),
        TrackId::Seurasaari => seurasaari(),
        TrackId::Suomenlinna => suomenlinna(),
        TrackId::Harmaja => harmaja(),
    }
}

fn points(list: &[(f32, f32, f32, f32)]) -> Vec<ControlPoint> {
    list.iter()
        .map(|&(x, z, half_width, calm)| ControlPoint { at: Vec2::new(x, z), half_width, calm })
        .collect()
}

fn marks(list: &[(f32, f32, MarkColour)]) -> Vec<(Along, MarkColour)> {
    list.iter().map(|&(percent, lateral, colour)| (Along { percent, lateral }, colour)).collect()
}

fn island(percent: f32, lateral: f32, radius: f32, height: f32, kind: IslandKind) -> IslandPlan {
    IslandPlan { place: Along { percent, lateral }, radius, height, kind }
}

fn ramp(percent: f32, lateral: f32, half_width: f32, length: f32, height: f32) -> RampPlan {
    RampPlan { place: Along { percent, lateral }, half_width, length, height }
}

fn crates(rows: &[(f32, u8)]) -> Vec<CrateRow> {
    rows.iter().map(|&(percent, count)| CrateRow { percent, count, spread: 3.6 }).collect()
}

fn kauppatori() -> TrackPlan {
    TrackPlan {
        id: TrackId::Kauppatori,
        theme: Theme::SummerDay,
        laps: 3,
        points: points(&[
            (-120.0, -56.0, 14.0, 0.4),
            (-64.0, -67.2, 14.0, 0.4),
            (0.0, -68.8, 14.0, 0.4),
            (64.0, -64.0, 14.0, 0.5),
            (112.0, -44.8, 14.0, 0.7),
            (126.4, -8.0, 14.0, 0.9),
            (104.0, 24.0, 13.0, 0.8),
            (64.0, 17.6, 12.0, 0.5),
            (24.0, -4.8, 12.0, 0.4),
            (-16.0, -3.2, 12.0, 0.4),
            (-46.0, 24.0, 11.5, 0.4),
            (-24.0, 54.0, 11.5, 0.5),
            (24.0, 57.6, 14.0, 0.7),
            (66.0, 57.0, 13.0, 0.8),
            (98.0, 67.0, 13.0, 0.9),
            (111.0, 92.0, 13.0, 1.0),
            (98.0, 117.0, 13.0, 1.0),
            (66.0, 128.0, 14.0, 1.0),
            (26.0, 127.0, 16.0, 1.0),
            (-24.0, 113.6, 22.0, 1.0),
            (-88.0, 97.6, 15.0, 0.9),
            (-132.0, 56.0, 14.0, 0.7),
            (-148.0, 0.0, 14.0, 0.5),
        ]),
        waves: vec![
            Wave::new(35.0, 0.26, 21.0, 1.6, 0.0),
            Wave::new(80.0, 0.16, 13.0, 1.3, 1.7),
            Wave::new(-20.0, 0.07, 7.0, 1.0, 4.1),
        ],
        islands: vec![island(78.0, 0.0, 7.0, 3.0, Rock)],
        marks: marks(&[
            (12.0, -2.0, Red),
            (18.5, 3.0, Green),
            (27.0, -1.0, Red),
            (36.0, 0.0, Red),
            (46.0, 1.0, Green),
            (53.0, 2.0, Red),
            (58.0, -1.0, Green),
            (64.5, 0.0, Red),
            (71.0, 0.0, Green),
            (86.0, 0.0, Red),
            (93.0, 2.0, Green),
        ]),
        ramps: vec![ramp(15.0, 0.0, 3.2, 7.0, 1.7), ramp(68.5, 6.0, 3.2, 7.0, 1.7)],
        crate_rows: crates(&[(8.0, 5), (40.0, 4), (74.0, 5)]),
        ferries: vec![],
    }
}

fn seurasaari() -> TrackPlan {
    TrackPlan {
        id: TrackId::Seurasaari,
        theme: Theme::AutumnMorning,
        laps: 3,
        points: points(&[
            (0.0, -118.0, 11.0, 0.5),
            (62.0, -122.0, 11.0, 0.5),
            (112.0, -90.0, 10.0, 0.6),
            (102.0, -42.0, 9.5, 0.6),
            (58.0, -14.0, 9.5, 0.5),
            (62.0, 28.0, 9.5, 0.5),
            (110.0, 50.0, 10.0, 0.7),
            (122.0, 98.0, 10.5, 0.9),
            (76.0, 130.0, 10.5, 1.0),
            (20.0, 112.0, 10.0, 0.8),
            (-14.0, 66.0, 9.5, 0.6),
            (-62.0, 52.0, 9.5, 0.6),
            (-106.0, 82.0, 10.0, 0.8),
            (-154.0, 58.0, 10.5, 1.0),
            (-154.0, 0.0, 10.5, 0.9),
            (-108.0, -30.0, 9.5, 0.6),
            (-100.0, -80.0, 10.0, 0.5),
            (-54.0, -112.0, 11.0, 0.5),
        ]),
        waves: vec![
            Wave::new(120.0, 0.22, 17.0, 1.5, 0.4),
            Wave::new(160.0, 0.13, 10.0, 1.2, 2.2),
            Wave::new(70.0, 0.05, 6.0, 1.0, 5.0),
        ],
        islands: vec![island(43.0, 1.5, 2.8, 2.4, Wooded), island(73.0, -1.5, 2.8, 2.4, Wooded)],
        marks: marks(&[
            (9.0, -2.0, Red),
            (15.5, 3.0, Red),
            (22.0, 0.0, Red),
            (29.0, 0.0, Green),
            (36.0, 1.0, Red),
            (50.0, 1.0, Red),
            (57.0, 0.0, Green),
            (66.0, 0.0, Red),
            (79.0, 1.0, Red),
            (86.0, 0.0, Green),
        ]),
        ramps: vec![ramp(46.8, -4.0, 2.8, 6.5, 1.5)],
        crate_rows: crates(&[(5.0, 4), (33.0, 4), (61.0, 4), (83.0, 3)]),
        ferries: vec![],
    }
}

fn suomenlinna() -> TrackPlan {
    TrackPlan {
        id: TrackId::Suomenlinna,
        theme: Theme::MidnightSun,
        laps: 3,
        points: points(&[
            (-64.4, -130.6, 16.0, 0.8),
            (9.2, -141.7, 16.0, 0.8),
            (82.8, -128.8, 15.0, 0.7),
            (130.6, -82.8, 12.0, 0.4),
            (127.0, -27.6, 10.5, 0.3),
            (92.0, 11.0, 11.0, 0.4),
            (101.2, 53.4, 13.0, 0.6),
            (147.2, 79.1, 15.0, 0.9),
            (161.9, 128.8, 17.0, 1.0),
            (119.6, 171.1, 18.0, 1.0),
            (46.0, 176.6, 25.0, 1.0),
            (-27.6, 163.8, 20.0, 0.9),
            (-66.2, 115.9, 13.0, 0.5),
            (-46.0, 64.4, 12.0, 0.4),
            (-69.9, 22.1, 11.0, 0.4),
            (-119.6, 12.9, 12.0, 0.4),
            (-156.4, 47.8, 13.0, 0.6),
            (-202.4, 36.8, 14.0, 0.7),
            (-213.4, -23.9, 15.0, 0.8),
            (-184.0, -79.1, 16.0, 0.8),
            (-128.8, -112.2, 16.0, 0.8),
        ]),
        waves: vec![
            Wave::new(15.0, 0.62, 31.0, 2.0, 0.0),
            Wave::new(60.0, 0.34, 20.0, 1.7, 1.1),
            Wave::new(-40.0, 0.16, 12.0, 1.3, 3.0),
            Wave::new(100.0, 0.06, 7.0, 1.0, 0.6),
        ],
        islands: vec![
            island(17.0, -4.0, 3.6, 3.0, Rock),
            island(47.0, 0.0, 9.0, 7.0, Wooded),
            island(84.0, 0.0, 4.4, 2.6, Rock),
        ],
        marks: marks(&[
            (6.0, 3.0, Green),
            (12.0, -3.0, Red),
            (22.0, 3.0, Red),
            (31.0, 1.0, Green),
            (37.0, 4.0, Red),
            (52.0, 0.0, Red),
            (58.0, 0.0, Green),
            (66.0, 0.0, Red),
            (77.0, 4.0, Red),
            (91.0, 0.0, Green),
        ]),
        ramps: vec![ramp(26.5, 0.0, 3.6, 8.0, 2.0), ramp(62.5, 3.0, 3.4, 7.0, 1.8)],
        crate_rows: crates(&[(9.0, 5), (34.5, 4), (55.0, 4), (80.0, 5)]),
        ferries: vec![Ferry {
            from: Vec2::new(-8.0, 290.0),
            to: Vec2::new(-8.0, 60.0),
            speed: 9.0,
            half_length: 15.0,
            half_beam: 4.5,
            wake: 0.95,
            pause: 5.0,
            head_start: 2.0,
        }],
    }
}

fn harmaja() -> TrackPlan {
    TrackPlan {
        id: TrackId::Harmaja,
        theme: Theme::WinterNight,
        laps: 3,
        points: points(&[
            (-86.0, -141.0, 18.0, 0.9),
            (0.0, -158.2, 19.0, 1.0),
            (87.7, -144.5, 20.0, 1.0),
            (158.2, -89.4, 26.0, 1.0),
            (178.9, -10.3, 18.0, 1.0),
            (141.0, 43.0, 16.0, 0.8),
            (151.4, 108.4, 16.0, 0.8),
            (101.5, 158.2, 17.0, 0.9),
            (34.4, 144.5, 17.0, 1.0),
            (-2.0, 101.0, 14.0, 1.0),
            (29.2, 51.6, 16.0, 0.9),
            (17.2, 0.0, 16.0, 0.9),
            (-37.8, -17.2, 17.0, 0.9),
            (-72.2, 25.8, 16.0, 0.9),
            (-103.2, 77.4, 16.0, 0.9),
            (-154.8, 96.3, 17.0, 1.0),
            (-206.4, 51.6, 18.0, 1.0),
            (-199.5, -34.4, 18.0, 1.0),
            (-153.1, -98.0, 18.0, 0.9),
        ]),
        waves: vec![
            Wave::new(80.0, 0.92, 44.0, 2.0, 0.0),
            Wave::new(50.0, 0.42, 30.0, 1.8, 2.0),
            Wave::new(115.0, 0.26, 22.0, 1.6, 4.4),
            Wave::new(20.0, 0.1, 12.0, 1.2, 1.0),
            Wave::new(-30.0, 0.06, 7.0, 1.0, 3.3),
        ],
        islands: vec![
            island(20.0, 0.0, 10.0, 6.0, Rock),
            island(40.0, -4.0, 4.4, 1.0, IceFloe),
            island(56.0, 5.0, 4.6, 1.0, IceFloe),
            island(83.0, -3.0, 5.0, 1.0, IceFloe),
        ],
        marks: marks(&[
            (4.0, -4.0, Red),
            (9.0, 4.0, Green),
            (27.0, 3.0, Red),
            (30.0, 0.0, Red),
            (36.0, 0.0, Green),
            (46.0, 3.0, Red),
            (61.0, -1.0, Green),
            (66.0, 2.0, Green),
            (76.0, 2.0, Red),
            (90.0, 0.0, Red),
        ]),
        ramps: vec![
            ramp(12.0, 5.0, 4.0, 9.0, 2.2),
            ramp(68.5, 2.0, 4.0, 9.0, 2.2),
            ramp(94.0, -4.0, 4.0, 9.0, 2.4),
        ],
        crate_rows: crates(&[(7.0, 5), (32.5, 5), (59.0, 4), (79.0, 5)]),
        ferries: vec![],
    }
}
