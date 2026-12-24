use std::collections::VecDeque;

use helsinking_sim::boat::BoatEvent;
use helsinking_sim::race::{Class, Event, Phase, Race, RaceConfig};
use helsinking_sim::{Input, Racer, TrackId};

#[derive(Default)]
struct Tally {
    walls: usize,
    hard_walls: usize,
    drifts: usize,
    tiers: usize,
    launches: usize,
    tricks: usize,
    clean: usize,
    landings: usize,
    missed: usize,
    passed: usize,
    items: usize,
    hits: usize,
    rescues: usize,
    slipstreams: usize,
    lead_changes: usize,
    steps: usize,
    airborne: usize,
    boosting: usize,
}

fn main() {
    println!(
        "track        class  best lap  winner  spread  avg m/s  top  walls(hard) drift/tier air/trick/clean  marks   items hits rescue slip leads  air% boost%"
    );
    in_parallel(report);
    println!("\nA player with slow reactions, average place out of 8 (race time):");
    in_parallel(|track, class| {
        let runs: Vec<_> = (0..8).map(|seed| slow_player(track, class, seed)).collect();
        let place = runs.iter().map(|run| run.0 as f32).sum::<f32>() / runs.len() as f32;
        let seconds = runs.iter().map(|run| run.1).sum::<f32>() / runs.len() as f32;
        format!("{:<12} {class:?} {place:.1} ({seconds:.0} s)", track.name())
    });
}

fn in_parallel(row: impl Fn(TrackId, Class) -> String + Sync) {
    std::thread::scope(|scope| {
        let row = &row;
        let rows: Vec<_> = TrackId::ALL
            .into_iter()
            .flat_map(|track| Class::ALL.map(|class| scope.spawn(move || row(track, class))))
            .collect();
        for line in rows {
            println!("{}", line.join().unwrap_or_else(|_| "a race went wrong".to_owned()));
        }
    });
}

fn slow_player(track: TrackId, class: Class, seed: u64) -> (usize, f32) {
    const REACTION_STEPS: usize = 12;
    let config = RaceConfig::against_rivals(track, class, Racer::Norppa, seed);
    let player = config.grid.len() - 1;
    let mut race = Race::new(&config);
    let mut delayed = VecDeque::from(vec![Input::default(); REACTION_STEPS]);
    while race.standings()[player].finish_time.is_none() {
        let wanted = race.autopilot(player);
        delayed.push_back(Input { throttle: 1.0, ..wanted });
        race.step(delayed.pop_front().unwrap_or_default());
        assert!(race.clock < 600.0, "{track:?} never ends");
    }
    let standing = &race.standings()[player];
    (standing.position, race.hud(player).race_seconds)
}

fn report(track: TrackId, class: Class) -> String {
    let races = 5;
    let mut tally = Tally::default();
    let (mut best_lap, mut winner, mut spread, mut speed, mut top) = (f32::MAX, 0.0, 0.0, 0.0, 0.0f32);
    for seed in 0..races {
        let mut race = Race::new(&RaceConfig { class, ..RaceConfig::demo(track, seed) });
        let mut leader = usize::MAX;
        while race.phase != Phase::Finished {
            race.step(Input::default());
            tally.count(&race);
            for boat in race.boats() {
                top = top.max(boat.speed());
                tally.steps += 1;
                tally.airborne += usize::from(boat.air_time > 0.2 && boat.airborne);
                tally.boosting += usize::from(boat.boost > 0.0);
            }
            let now = race.standings().iter().position(|s| s.position == 1).unwrap_or(leader);
            if now != leader && race.phase == Phase::Racing {
                tally.lead_changes += 1;
                leader = now;
            }
            assert!(race.clock < 600.0, "{track:?} never ends");
        }
        let results = race.results();
        winner += results[0].seconds;
        spread += results[7].seconds - results[0].seconds;
        speed += race.track.length * f32::from(race.track.laps) / results[0].seconds;
        for standing in race.standings() {
            best_lap = best_lap.min(standing.best_lap.unwrap_or(f32::MAX));
        }
    }
    let n = races as f32;
    let per_boat = |count: usize| count as f32 / (n * 8.0);
    format!(
        "{:<12} {:<6} {best_lap:>7.1} {:>8.1} {:>7.1} {:>7.1} {top:>5.1} {:>6.1}({:.1}) {:>6.1}/{:.1} {:>7.1}/{:.1}/{:.0}% {:>6.0}% {:>6.1} {:>4.1} {:>5.2} {:>5.1} {:>5.1} {:>5.0} {:>5.0}",
        track.name(),
        format!("{class:?}"),
        winner / n,
        spread / n,
        speed / n,
        per_boat(tally.walls),
        per_boat(tally.hard_walls),
        per_boat(tally.drifts),
        per_boat(tally.tiers),
        per_boat(tally.launches),
        per_boat(tally.tricks),
        100.0 * tally.clean as f32 / tally.landings.max(1) as f32,
        100.0 * tally.passed as f32 / (tally.passed + tally.missed).max(1) as f32,
        per_boat(tally.items),
        per_boat(tally.hits),
        per_boat(tally.rescues),
        per_boat(tally.slipstreams),
        tally.lead_changes as f32 / n,
        100.0 * tally.airborne as f32 / tally.steps as f32,
        100.0 * tally.boosting as f32 / tally.steps as f32,
    )
}

impl Tally {
    fn count(&mut self, race: &Race) {
        for event in race.events() {
            match event {
                Event::WallHit { strength, .. } => {
                    self.walls += 1;
                    self.hard_walls += usize::from(*strength > 0.35);
                }
                Event::Boat { event, .. } => match event {
                    BoatEvent::DriftStart => self.drifts += 1,
                    BoatEvent::DriftTier(_) => self.tiers += 1,
                    BoatEvent::Trick => self.tricks += 1,
                    BoatEvent::Landing { clean, .. } => {
                        self.landings += 1;
                        self.clean += usize::from(*clean);
                    }
                    BoatEvent::Launch => self.launches += 1,
                    _ => {}
                },
                Event::MarkPassed { .. } => self.passed += 1,
                Event::MarkMissed { .. } => self.missed += 1,
                Event::ItemUsed { .. } => self.items += 1,
                Event::Hit { .. } => self.hits += 1,
                Event::Rescued { .. } => self.rescues += 1,
                Event::Slipstream { .. } => self.slipstreams += 1,
                _ => {}
            }
        }
    }
}
