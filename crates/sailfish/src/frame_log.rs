// SPDX-License-Identifier: GPL-3.0-or-later
use std::io::{BufWriter, Stdout, Write};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const FLUSH_EVERY: u32 = 60;

pub struct FrameLog(Option<Mutex<Log>>);

struct Log {
    out: BufWriter<Stdout>,
    frames: u32,
}

impl FrameLog {
    pub fn from_env() -> Self {
        Self(wanted().then(|| Mutex::new(Log { out: BufWriter::new(std::io::stdout()), frames: 0 })))
    }

    pub fn shown(&self, since: Instant) {
        let Some(Ok(mut log)) = self.0.as_ref().map(Mutex::lock) else {
            return;
        };
        let _ = writeln!(log.out, "{}", line(monotonic(), since.elapsed()));
        log.frames += 1;
        if log.frames.is_multiple_of(FLUSH_EVERY) {
            let _ = log.out.flush();
        }
    }
}

pub struct Pace<const STEPS: usize> {
    wanted: bool,
    names: [&'static str; STEPS],
    totals: [Duration; STEPS],
    last: Instant,
    frames: u32,
}

impl<const STEPS: usize> Pace<STEPS> {
    pub fn from_env(names: [&'static str; STEPS]) -> Self {
        Self { wanted: wanted(), names, totals: [Duration::ZERO; STEPS], last: Instant::now(), frames: 0 }
    }

    pub fn step(&mut self, step: usize) {
        self.until(step, Instant::now());
    }

    pub fn until(&mut self, step: usize, now: Instant) {
        self.totals[step] += now.saturating_duration_since(self.last);
        self.last = now;
    }

    pub fn frame(&mut self) {
        self.frames += 1;
        if self.frames == FLUSH_EVERY {
            if self.wanted {
                eprintln!("{}", self.summary());
            }
            self.totals = [Duration::ZERO; STEPS];
            self.frames = 0;
        }
    }

    fn summary(&self) -> String {
        let mean = |total: &Duration| total.as_secs_f64() * 1000.0 / f64::from(self.frames.max(1));
        let steps: Vec<_> =
            self.names.iter().zip(&self.totals).map(|(name, t)| format!("{name} {:.1}", mean(t))).collect();
        format!("Pace in ms: {}", steps.join(", "))
    }
}

fn wanted() -> bool {
    std::env::var_os("HARNESS_FRAMELOG").is_some_and(|value| value == "1")
}

fn line(at: Duration, present: Duration) -> String {
    format!("[{:.4}] Frame shown, present {:.2} ms", at.as_secs_f64(), present.as_secs_f64() * 1000.0)
}

fn monotonic() -> Duration {
    let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
    Duration::new(now.tv_sec.unsigned_abs(), u32::try_from(now.tv_nsec).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pace_names_the_mean_of_each_step() {
        let mut pace = Pace::from_env(["wait", "draw"]);
        let start = pace.last;
        pace.until(0, start + Duration::from_millis(4));
        pace.until(1, start + Duration::from_millis(14));
        pace.until(0, start + Duration::from_millis(22));
        pace.frames = 2;
        assert_eq!(pace.summary(), "Pace in ms: wait 6.0, draw 5.0");
    }

    #[test]
    fn line_reads_as_harness_expects() {
        let line = line(Duration::from_millis(12_345), Duration::from_micros(1_500));
        assert_eq!(line, "[12.3450] Frame shown, present 1.50 ms");
    }
}
