// SPDX-License-Identifier: GPL-3.0-or-later
pub const RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;

#[cfg(feature = "device")]
pub use player::Player;

pub trait Synth: Send + 'static {
    fn render(&mut self, interleaved: &mut [f32]);
}

impl<F: FnMut(&mut [f32]) + Send + 'static> Synth for F {
    fn render(&mut self, interleaved: &mut [f32]) {
        self(interleaved);
    }
}

#[cfg(feature = "device")]
mod player {
    use std::sync::{Arc, Condvar, Mutex, PoisonError};
    use std::thread;
    use std::time::Duration;

    use super::{CHANNELS, Synth};
    use crate::pulse::Output;

    const BLOCK_FRAMES: usize = 480;
    const RETRY: Duration = Duration::from_secs(2);

    #[derive(Default)]
    struct Gate {
        playing: Mutex<bool>,
        changed: Condvar,
    }

    impl Gate {
        fn set(&self, playing: bool) {
            *self.playing.lock().unwrap_or_else(PoisonError::into_inner) = playing;
            self.changed.notify_all();
        }

        fn is_open(&self) -> bool {
            *self.playing.lock().unwrap_or_else(PoisonError::into_inner)
        }

        fn wait_open(&self) {
            let playing = self.playing.lock().unwrap_or_else(PoisonError::into_inner);
            drop(self.changed.wait_while(playing, |playing| !*playing));
        }
    }

    pub struct Player(Arc<Gate>);

    impl Player {
        pub fn start(mut synth: Box<dyn Synth>) -> Result<Self, String> {
            let gate = Arc::new(Gate::default());
            let inner = gate.clone();
            thread::Builder::new()
                .name("sound".into())
                .spawn(move || {
                    loop {
                        inner.wait_open();
                        if let Err(error) = play(&inner, synth.as_mut()) {
                            bevy::log::warn!("sound stopped: {error}");
                            thread::sleep(RETRY);
                        }
                    }
                })
                .map_err(|e| format!("sound thread: {e}"))?;
            Ok(Self(gate))
        }

        pub fn set_playing(&self, playing: bool) {
            self.0.set(playing);
        }
    }

    fn play(gate: &Gate, synth: &mut dyn Synth) -> Result<(), String> {
        let mut output = Output::open(c"helsinking")?;
        let mut block = [0.0; BLOCK_FRAMES * CHANNELS];
        while gate.is_open() {
            synth.render(&mut block);
            output.write(&block)?;
        }
        Ok(())
    }
}
