//! The sound of a timer.

use std::{
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Comes with nearly every desktop.
const SOUND: &str = "/usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga";

/// Players for PipeWire and PulseAudio.
const PLAYERS: [&str; 2] = ["pw-play", "paplay"];

/// After this it is only a message on the screen.
const LONGEST: Duration = Duration::from_secs(60);

/// Rings until it is dropped. Silent when there is nothing to play it with.
pub struct Bell {
    stop: Option<Sender<()>>,
    ringing: Option<JoinHandle<()>>,
}

impl Bell {
    pub fn ring() -> Self {
        let (stop, stopped) = mpsc::channel();
        let ringing = thread::spawn(move || {
            let start = Instant::now();
            while start.elapsed() < LONGEST {
                let Some(mut player) = play() else { return };
                // Until it has played, or has to stop.
                while matches!(player.try_wait(), Ok(None)) {
                    if is_over(stopped.recv_timeout(Duration::from_millis(50))) {
                        let _ = player.kill();
                        let _ = player.wait();
                        return;
                    }
                }
                if is_over(stopped.recv_timeout(Duration::from_millis(800))) {
                    return;
                }
            }
        });
        Self {
            stop: Some(stop),
            ringing: Some(ringing),
        }
    }
}

impl Drop for Bell {
    fn drop(&mut self) {
        // The thread sees that nobody can send any more.
        self.stop.take();
        if let Some(ringing) = self.ringing.take() {
            let _ = ringing.join();
        }
    }
}

fn is_over(message: Result<(), RecvTimeoutError>) -> bool {
    message != Err(RecvTimeoutError::Timeout)
}

fn play() -> Option<Child> {
    if !Path::new(SOUND).exists() {
        return None;
    }
    PLAYERS.iter().find_map(|player| {
        Command::new(player)
            .arg(SOUND)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    })
}
