//! The countdown, and how long the recording is without its pauses.

use std::time::{Duration, Instant};

/// Between the last number and the first picture, so the number is gone by then.
const CLEARING: Duration = Duration::from_millis(250);

pub struct Clock {
    phase: Phase,
    recorded: Duration,
}

enum Phase {
    /// Counts down until then, and starts after [`CLEARING`].
    Waiting {
        until: Instant,
        left: Duration,
    },
    Running {
        last: Instant,
    },
}

impl Clock {
    pub fn start(now: Instant, countdown: Duration) -> Self {
        let phase = if countdown.is_zero() {
            Phase::Running { last: now }
        } else {
            Phase::Waiting {
                until: now + countdown,
                left: countdown,
            }
        };
        Self {
            phase,
            recorded: Duration::ZERO,
        }
    }

    /// Returns whether the countdown ended, and the recording has to start.
    pub fn tick(&mut self, now: Instant, is_paused: bool) -> bool {
        match &mut self.phase {
            // Someone else started it already.
            Phase::Waiting { .. } if !is_paused => {
                self.phase = Phase::Running { last: now };
                false
            }
            Phase::Waiting { until, left } => {
                *left = until.saturating_duration_since(now);
                let is_over = now >= *until + CLEARING;
                if is_over {
                    self.phase = Phase::Running { last: now };
                }
                is_over
            }
            Phase::Running { last } => {
                if !is_paused {
                    self.recorded += now.saturating_duration_since(*last);
                }
                *last = now;
                false
            }
        }
    }

    pub fn is_waiting(&self) -> bool {
        matches!(self.phase, Phase::Waiting { .. })
    }

    /// The number to show.
    pub fn count(&self) -> Option<u64> {
        match self.phase {
            Phase::Waiting { left, .. } if !left.is_zero() => {
                Some(left.as_millis().div_ceil(1000) as u64)
            }
            _ => None,
        }
    }

    pub fn recorded(&self) -> Duration {
        self.recorded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_is_gone_before_it_starts() {
        let zero = Instant::now();
        let at = |millis| zero + Duration::from_millis(millis);
        let mut clock = Clock::start(zero, Duration::from_secs(3));
        assert_eq!(clock.count(), Some(3));
        assert!(!clock.tick(at(2100), true));
        assert_eq!(clock.count(), Some(1));
        assert!(!clock.tick(at(3050), true));
        assert_eq!((clock.count(), clock.is_waiting()), (None, true));
        assert!(clock.tick(at(3300), true));
        assert!(!clock.tick(at(4300), false));
        assert_eq!(clock.recorded(), Duration::from_secs(1));
        clock.tick(at(9000), true);
        clock.tick(at(9500), false);
        assert_eq!(clock.recorded(), Duration::from_millis(1500));
    }
}
