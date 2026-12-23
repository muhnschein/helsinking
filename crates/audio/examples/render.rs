use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

use helsinking_audio::{Engine, Handle, RivalEngine, Sfx, Synth, Track};

const RATE: u32 = 48_000;

fn write_wav(path: &Path, samples: &[f32]) -> Result<(), Box<dyn Error>> {
    let mut f = BufWriter::new(File::create(path)?);
    let bytes = u32::try_from(samples.len() * 2)?;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + bytes).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16_u32.to_le_bytes())?;
    f.write_all(&1_u16.to_le_bytes())?;
    f.write_all(&2_u16.to_le_bytes())?;
    f.write_all(&RATE.to_le_bytes())?;
    f.write_all(&(RATE * 4).to_le_bytes())?;
    f.write_all(&4_u16.to_le_bytes())?;
    f.write_all(&16_u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&bytes.to_le_bytes())?;
    for s in samples {
        f.write_all(&((s * 32_767.0).round() as i16).to_le_bytes())?;
    }
    Ok(f.flush()?)
}

fn run(synth: &mut Synth, seconds: f32, out: &mut Vec<f32>) {
    let mut left = (seconds * RATE as f32) as usize;
    while left > 0 {
        let frames = left.min(480);
        let start = out.len();
        out.resize(start + frames * 2, 0.0);
        synth.render(&mut out[start..]);
        left -= frames;
    }
}

fn reel(dir: &Path) -> Result<(), Box<dyn Error>> {
    let (handle, mut synth) = helsinking_audio::new(RATE);
    let mut out = Vec::new();
    for sfx in Sfx::ALL {
        println!("{:7.2} s  {sfx:?}", out.len() as f32 / 2.0 / RATE as f32);
        handle.play(sfx, 1.0, 0.0);
        run(&mut synth, 3.0, &mut out);
    }
    write_wav(&dir.join("effects.wav"), &out)?;

    let (handle, mut synth) = helsinking_audio::new(RATE);
    let mut out = Vec::new();
    handle.set_weather(0.4, 0.3);
    for step in 0..1_200 {
        let t = step as f32 / 60.0;
        drive(&handle, t);
        run(&mut synth, 1.0 / 60.0, &mut out);
    }
    write_wav(&dir.join("drive.wav"), &out)?;
    Ok(())
}

fn drive(handle: &Handle, t: f32) {
    let speed = ((t - 3.0) / 3.0).clamp(0.0, 1.0) * (1.0 - ((t - 17.0) / 2.0).clamp(0.0, 1.0));
    let boost = f32::from(u8::from((11.0..12.5).contains(&t)));
    let airborne = f32::from(u8::from((14.0..15.0).contains(&t)));
    let drift = f32::from(u8::from((8.0..11.0).contains(&t)));
    handle.set_engine(Some(Engine {
        speed: speed + 0.25 * boost,
        throttle: f32::from(u8::from((3.0..17.0).contains(&t))),
        airborne,
        boost,
    }));
    handle.set_drift(drift, drift * ((t - 8.0) / 3.0).clamp(0.0, 1.0));
    handle.set_rival(
        0,
        Some(RivalEngine {
            speed: 0.9,
            distance: 4.0 + (t - 7.0).abs() * 9.0,
            pan: ((t - 7.0) * 0.7).clamp(-1.0, 1.0),
        }),
    );
}

fn benchmark() {
    let (handle, mut synth) = helsinking_audio::new(RATE);
    for track in Track::ALL {
        handle.set_music(Some(track));
        handle.set_intensity(1.0);
        handle.set_final_lap(true);
        handle.set_weather(1.0, 1.0);
        handle.set_drift(1.0, 0.8);
        handle.set_underwater(0.5);
        handle.set_engine(Some(Engine { speed: 1.0, throttle: 1.0, airborne: 0.2, boost: 1.0 }));
        for slot in 0..3 {
            let rival = RivalEngine { speed: 0.9, distance: 5.0, pan: 0.3 };
            handle.set_rival(slot, Some(rival));
        }
        let mut buffer = vec![0.0; 480 * 2];
        let mut worst = 0.0_f64;
        let start = Instant::now();
        for i in 0..6_000 {
            if i % 25 == 0 {
                handle.play(Sfx::Splash, 1.0, 0.0);
                handle.play(Sfx::Shield, 1.0, 0.0);
            }
            let one = Instant::now();
            synth.render(&mut buffer);
            worst = worst.max(one.elapsed().as_secs_f64());
        }
        println!(
            "{track:?}: {:.2} % of one core, slowest 10 ms buffer took {:.2} ms",
            100.0 * start.elapsed().as_secs_f64() / 60.0,
            worst * 1e3
        );
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir)?;
    benchmark();
    for track in Track::ALL {
        for (name, intensity) in [("", 1.0), ("-calm", 0.15)] {
            let (handle, mut synth) = helsinking_audio::new(RATE);
            handle.set_intensity(intensity);
            handle.set_music(Some(track));
            let (intro, loop_length) = track.lengths();
            let mut out = Vec::new();
            run(&mut synth, intro + loop_length + 4.0, &mut out);
            write_wav(&dir.join(format!("{track:?}{name}.wav")), &out)?;
        }
        println!("{track:?}: intro and loop {:?} s", track.lengths());
    }
    reel(dir)
}
