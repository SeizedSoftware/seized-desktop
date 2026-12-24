use std::time::{Duration, Instant};

/// Counts ticks from a fixed start, so small delays do not add up.
pub struct Clock {
    start: Instant,
    interval: Duration,
    ticks: u32,
}

impl Clock {
    pub fn start(start: Instant, interval: Duration) -> Self {
        Self {
            start,
            interval,
            ticks: 0,
        }
    }

    /// When the next tick is.
    pub fn next(&self) -> Instant {
        self.start + self.interval * self.ticks
    }

    /// Leaves out a pause.
    pub fn skip(&mut self, pause: Duration) {
        self.start += pause;
    }

    /// How many ticks have passed since the last time this was asked.
    pub fn due(&mut self, now: Instant) -> u32 {
        let mut due = 0;
        while self.next() <= now {
            self.ticks += 1;
            due += 1;
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_ticks_are_caught_up_and_never_counted_twice() {
        let start = Instant::now();
        let after = |millis| start + Duration::from_millis(millis);
        let mut clock = Clock::start(start, Duration::from_millis(10));
        assert_eq!(clock.due(start), 1);
        assert_eq!(clock.due(after(9)), 0);
        assert_eq!(clock.due(after(35)), 3);
        assert_eq!(clock.next(), after(40));
        clock.skip(Duration::from_millis(100));
        assert_eq!(clock.due(after(139)), 0);
        assert_eq!(clock.due(after(140)), 1);
    }
}
