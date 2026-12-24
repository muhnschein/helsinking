use helsinking_audio::{Engine, Handle, RIVALS, RivalEngine, Sfx, Synth, Track};

const RATE: u32 = 16_000;

fn render(synth: &mut Synth, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0; (seconds * RATE as f32) as usize * 2];
    for chunk in out.chunks_mut(2 * 333) {
        synth.render(chunk);
    }
    out
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

fn check(x: &[f32], what: &str) {
    assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "{what}");
}

fn everything_on(handle: &Handle) {
    handle.set_intensity(1.0);
    handle.set_weather(1.0, 1.0);
    handle.set_drift(1.0, 1.0);
    handle.set_engine(Some(Engine { speed: 1.5, throttle: 1.0, airborne: 1.0, boost: 1.0 }));
    for slot in 0..=RIVALS {
        let rival = RivalEngine { speed: 1.0, distance: 0.0, pan: 1.0 };
        handle.set_rival(slot, Some(rival));
    }
}

#[test]
fn every_piece_plays_and_loops_without_a_gap() {
    for track in Track::ALL {
        let (handle, mut synth) = helsinking_audio::new(RATE);
        handle.set_intensity(1.0);
        handle.set_music(Some(track));
        let (intro, looped) = track.lengths();
        let music = render(&mut synth, intro + looped + 2.0);
        check(&music, "music");
        assert_eq!(synth.music_loops(), 1, "{track:?}");
        for (i, part) in music.chunks(RATE as usize / 5 * 2).enumerate() {
            assert!(rms(part) > 0.004, "{track:?} fades out at {} s", i as f32 / 5.0);
        }
        let at = |seconds: f32| (seconds * RATE as f32) as usize * 2;
        let first = rms(&music[at(intro)..at(intro + 1.5)]);
        let again = rms(&music[at(intro + looped)..at(intro + looped + 1.5)]);
        assert!((0.75..1.33).contains(&(first / again)), "{track:?}: {first} {again}");
    }
}

#[test]
fn every_effect_is_heard_and_ends() {
    for sfx in Sfx::ALL {
        let (handle, mut synth) = helsinking_audio::new(RATE);
        handle.play(sfx, 1.0, 0.0);
        let sound = render(&mut synth, 1.0);
        check(&sound, "effect");
        assert!(rms(&sound) > 0.003, "{sfx:?} is too quiet");
        render(&mut synth, 6.0);
        assert!(rms(&render(&mut synth, 0.5)) < 1e-3, "{sfx:?} hangs");
    }
}

#[test]
fn silence_when_nothing_is_on() {
    let (_, mut synth) = helsinking_audio::new(RATE);
    assert!(rms(&render(&mut synth, 1.0)) < 1e-6);
}

#[test]
fn full_load_stays_in_range() {
    let (handle, mut synth) = helsinking_audio::new(RATE);
    everything_on(&handle);
    handle.set_music(Some(Track::Suomenlinna));
    for _ in 0..20 {
        for sfx in Sfx::ALL {
            handle.play(sfx, 1.0, 1.0);
        }
        check(&render(&mut synth, 0.2), "full load");
    }
}

#[test]
fn bad_input_is_harmless() {
    let (handle, mut synth) = helsinking_audio::new(0);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1e30, 1e30] {
        handle.play(Sfx::Hit, bad, bad);
        handle.set_drift(bad, bad);
        handle.set_weather(bad, bad);
        handle.set_intensity(bad);
        handle.set_underwater(bad);
        handle.set_music_volume(bad);
        handle.set_sfx_volume(bad);
        handle.set_engine(Some(Engine { speed: bad, throttle: bad, airborne: bad, boost: bad }));
        let rival = RivalEngine { speed: bad, distance: bad, pan: bad };
        handle.set_rival(1, Some(rival));
        handle.set_music(Some(Track::Title));
        check(&render(&mut synth, 0.5), "bad input");
    }
}

#[test]
fn same_orders_give_the_same_sound() {
    let play = || {
        let (handle, mut synth) = helsinking_audio::new(RATE);
        everything_on(&handle);
        handle.set_music(Some(Track::Harmaja));
        handle.play(Sfx::Splash, 0.7, 0.2);
        render(&mut synth, 4.0)
    };
    assert_eq!(play(), play());
}

#[test]
fn pause_quiets_the_race_but_not_the_menus() {
    let (handle, mut synth) = helsinking_audio::new(RATE);
    everything_on(&handle);
    render(&mut synth, 1.0);
    handle.set_paused(true);
    render(&mut synth, 1.0);
    assert!(rms(&render(&mut synth, 0.5)) < 1e-3);
    handle.play(Sfx::MenuSelect, 1.0, 0.0);
    assert!(rms(&render(&mut synth, 0.2)) > 0.01);
}

#[test]
fn final_lap_plays_faster() {
    let (handle, mut synth) = helsinking_audio::new(RATE);
    handle.set_music(Some(Track::Results));
    handle.set_final_lap(true);
    let (intro, looped) = Track::Results.lengths();
    render(&mut synth, (intro + looped) / 1.1 + 0.5);
    assert_eq!(synth.music_loops(), 1);
}
