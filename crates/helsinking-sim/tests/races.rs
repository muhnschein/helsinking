use std::collections::BTreeSet;
use std::sync::Arc;

use helsinking_sim::boat::BoatEvent;
use helsinking_sim::progress::{Cup, GhostRecorder, Medal, Progress};
use helsinking_sim::race::{Class, Event, Hazard, Phase, Race, RaceConfig, STEP};
use helsinking_sim::{Input, Item, Racer, Track, TrackId, tracks};

const AHEAD: Input = Input { steer: 0.0, throttle: 1.0, brake: false, drift: false, item: false };

fn past_countdown(race: &mut Race) {
    while race.phase != Phase::Racing {
        race.step(Input::default());
    }
}

fn autopilot_until(race: &mut Race, seconds: f32) -> Vec<Event> {
    let mut events = Vec::new();
    while race.clock < seconds && race.phase != Phase::Finished {
        let input = race.player.map_or(Input::default(), |player| race.autopilot(player));
        race.step(input);
        events.extend_from_slice(race.events());
    }
    events
}

fn finish(race: &mut Race) -> Vec<Event> {
    let events = autopilot_until(race, 600.0);
    assert_eq!(race.phase, Phase::Finished);
    events
}

#[test]
fn every_track_and_class_can_be_raced_to_the_end() {
    std::thread::scope(|scope| {
        for track in TrackId::ALL {
            for mirrored in [false, true] {
                scope.spawn(move || {
                    let config = RaceConfig { mirrored, ..RaceConfig::demo(track, 5) };
                    let shared = Arc::new(Track::build(tracks::plan(track), mirrored));
                    for class in Class::ALL {
                        let mut race =
                            Race::on_track(shared.clone(), &RaceConfig { class, ..config.clone() });
                        let events = finish(&mut race);
                        let places: BTreeSet<usize> = race.results().iter().map(|r| r.position).collect();
                        assert_eq!(places, (1..=8).collect());
                        assert!((60.0..240.0).contains(&race.results()[0].seconds));
                        let rescues = events.iter().filter(|e| matches!(e, Event::Rescued { .. })).count();
                        assert!(rescues <= 2, "{track:?} {class:?}: {rescues} rescues");
                        for boat in race.boats() {
                            assert!(boat.position.is_finite() && boat.rotation.is_normalized());
                        }
                    }
                });
            }
        }
    });
}

#[test]
fn the_same_seed_gives_the_same_race() {
    let config = RaceConfig::against_rivals(TrackId::Suomenlinna, Class::Hp15, Racer::Kettu, 11);
    let run = |config: &RaceConfig| {
        let mut race = Race::new(config);
        let events = autopilot_until(&mut race, 40.0);
        (events, race.boats().iter().map(|b| b.position).collect::<Vec<_>>())
    };
    assert!(run(&config) == run(&config));
    assert!(run(&config) != run(&RaceConfig { seed: 12, ..config.clone() }));
}

#[test]
fn boats_stay_inside_the_channel_and_above_the_sea_bed() {
    let mut race = Race::new(&RaceConfig::demo(TrackId::Harmaja, 2));
    past_countdown(&mut race);
    while race.clock < 60.0 {
        race.step(Input::default());
        for (boat, standing) in race.boats().iter().zip(race.standings()) {
            assert!(standing.place.lateral.abs() < standing.place.half_width + 0.5);
            let above = boat.position.y - race.sea.height(boat.at());
            assert!((-1.2..12.0).contains(&above), "{above} m above the water");
        }
    }
}

#[test]
fn nobody_moves_before_go_and_a_well_timed_press_gives_a_flying_start() {
    let start = |press_at: Option<f32>| {
        let mut race = Race::new(&RaceConfig::time_trial(TrackId::Kauppatori, Class::Hp6, Racer::Norppa));
        let begin = race.boats()[0].at();
        while let Phase::Countdown { left } = race.phase {
            assert!(race.boats()[0].at().distance(begin) < 0.5);
            race.step(Input { drift: press_at.is_some_and(|at| left <= at), ..AHEAD });
        }
        for _ in 0..90 {
            race.step(AHEAD);
        }
        race.boats()[0].at().distance(begin)
    };
    let plain = start(None);
    assert!(start(Some(0.3)) > plain * 1.3);
    assert!((start(Some(2.0)) - plain).abs() < 1.0);
}

#[test]
fn countdown_beeps_three_two_one() {
    let mut race = Race::new(&RaceConfig::demo(TrackId::Kauppatori, 1));
    let mut beeps = Vec::new();
    while race.phase != Phase::Racing {
        race.step(Input::default());
        beeps.extend(race.events().iter().filter(|e| matches!(e, Event::Countdown(_) | Event::Go)).copied());
    }
    assert_eq!(beeps, [Event::Countdown(3), Event::Countdown(2), Event::Countdown(1), Event::Go]);
}

#[test]
fn sailing_backwards_never_earns_a_lap() {
    let mut race = Race::new(&RaceConfig::time_trial(TrackId::Kauppatori, Class::Hp2, Racer::Norppa));
    past_countdown(&mut race);
    let mut warned = false;
    while race.clock < 60.0 {
        let boat = &race.boats()[0];
        let back = -race.standings()[0].place.tangent;
        let turn = boat.forward().perp_dot(back);
        let steer = if boat.forward().dot(back) < 0.0 { 1.0 } else { (turn * 3.0).clamp(-1.0, 1.0) };
        race.step(Input { steer, ..AHEAD });
        warned |= race.hud(0).wrong_way;
        assert!(!race.events().iter().any(|e| matches!(e, Event::LapDone { .. })));
    }
    assert!(warned);
    assert!(race.standings()[0].total < -100.0);
}

fn chase() -> Race {
    let config = RaceConfig {
        grid: vec![Racer::Norppa, Racer::Kettu],
        player: Some(1),
        ..RaceConfig::demo(TrackId::Kauppatori, 4)
    };
    let mut race = Race::new(&config);
    autopilot_until(&mut race, 3.0);
    race
}

#[test]
fn a_gull_finds_the_boat_ahead() {
    let mut race = chase();
    race.give_item(1, Item::Gull);
    race.step(Input { item: true, ..AHEAD });
    let events = autopilot_until(&mut race, 17.0);
    assert!(events.contains(&Event::Hit { boat: 0, by: 1, hazard: Hazard::Gull }), "{events:?}");
}

#[test]
fn coffee_boosts_and_a_pot_pours_three_times() {
    let mut race = Race::new(&RaceConfig::time_trial(TrackId::Kauppatori, Class::Hp6, Racer::Norppa));
    past_countdown(&mut race);
    race.give_item(0, Item::CoffeePot);
    let mut boosts = 0;
    for step in 0..60 {
        race.step(Input { item: step % 10 == 0, ..AHEAD });
        boosts += race
            .events()
            .iter()
            .filter(|e| matches!(e, Event::Boat { event: BoatEvent::Boost { .. }, .. }))
            .count();
    }
    assert_eq!(boosts, 3);
    assert_eq!(race.boats()[0].item, None);
}

#[test]
fn holding_the_item_button_uses_one_item_only() {
    let mut race = Race::new(&RaceConfig::time_trial(TrackId::Kauppatori, Class::Hp6, Racer::Norppa));
    past_countdown(&mut race);
    race.give_item(0, Item::CoffeePot);
    for _ in 0..60 {
        race.step(Input { item: true, ..AHEAD });
    }
    assert_eq!(race.boats()[0].item.map(|held| held.uses), Some(2));
}

#[test]
fn a_life_ring_takes_the_hit() {
    let mut race = chase();
    race.give_item(0, Item::LifeRing);
    while !race.boats()[0].shield {
        let input = race.autopilot(1);
        race.step(Input { item: false, ..input });
        assert!(race.clock < 20.0);
    }
    race.give_item(1, Item::Gull);
    let mut events = Vec::new();
    while race.boats()[0].shield {
        let input = race.autopilot(1);
        race.step(Input { item: true, ..input });
        events.extend_from_slice(race.events());
        assert!(race.clock < 40.0);
    }
    assert!(events.contains(&Event::Blocked { boat: 0 }));
    assert!(!events.iter().any(|e| matches!(e, Event::Hit { boat: 0, .. })));
}

#[test]
fn hits_never_come_back_to_back() {
    let mut race = Race::new(&RaceConfig::demo(TrackId::Suomenlinna, 9));
    let mut last_hit = [f32::MIN; 8];
    while race.phase != Phase::Finished {
        race.step(Input::default());
        for event in race.events() {
            if let Event::Hit { boat, .. } = *event {
                assert!(race.clock - last_hit[boat] > 2.0);
                last_hit[boat] = race.clock;
            }
        }
    }
}

#[test]
fn a_cup_runs_every_track_and_hands_out_a_medal() {
    let mut cup = Cup::new(Class::Hp2, false, Racer::Hanhi, 3);
    let mut progress = Progress::default();
    let mut sailed = Vec::new();
    while let Some(config) = cup.next_race() {
        assert_eq!(config.grid[config.player.unwrap()], Racer::Hanhi);
        sailed.push(config.track);
        let mut race = Race::new(&config);
        finish(&mut race);
        assert!(progress.finish_race(&race));
        cup.record(&race.results());
    }
    assert_eq!(sailed, TrackId::ALL);
    assert!(cup.table().windows(2).all(|pair| pair[0].1 >= pair[1].1));
    assert_eq!(cup.table().iter().map(|entry| entry.1).sum::<u16>(), 4 * 58);
    progress.finish_cup(&cup);
    assert_eq!(progress.medal(Class::Hp2, false), cup.medal());
    assert!(progress.record(TrackId::Harmaja, Class::Hp2, false).best_lap.is_some());

    let saved = serde_json::to_string(&progress).unwrap();
    assert_eq!(serde_json::from_str::<Progress>(&saved).unwrap(), progress);
}

#[test]
fn an_older_save_still_loads_and_gold_unlocks_the_mirror() {
    let old: Progress = serde_json::from_str(r#"{"version":1,"medals":{"15hp":"Gold"}}"#).unwrap();
    assert_eq!(old.medal(Class::Hp15, false), Some(Medal::Gold));
    assert!(old.mirror_unlocked());
    assert!(!Progress::default().mirror_unlocked());
}

#[test]
fn a_ghost_follows_the_recorded_run() {
    let mut race = Race::new(&RaceConfig::time_trial(TrackId::Seurasaari, Class::Hp6, Racer::Kani));
    let mut recorder = GhostRecorder::default();
    let mut seen = Vec::new();
    while race.phase != Phase::Finished {
        let input = race.autopilot(0);
        race.step(input);
        recorder.watch(&race);
        if race.clock > 0.0 {
            seen.push((race.clock, race.boats()[0].position));
        }
    }
    let ghost = recorder.finish(&race).expect("finished");
    for (clock, position) in seen.iter().step_by(37) {
        let (at, _) = ghost.pose(*clock - STEP).expect("still sailing");
        assert!(at.distance(*position) < 2.0, "{at} {position} at {clock}");
    }
    assert!(ghost.pose(ghost.seconds + 5.0).is_none());
}
