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
        let wanted = std::env::var_os("HARNESS_FRAMELOG").is_some_and(|value| value == "1");
        Self(wanted.then(|| Mutex::new(Log { out: BufWriter::new(std::io::stdout()), frames: 0 })))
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
    fn line_reads_as_harness_expects() {
        let line = line(Duration::from_millis(12_345), Duration::from_micros(1_500));
        assert_eq!(line, "[12.3450] Frame shown, present 1.50 ms");
    }
}
