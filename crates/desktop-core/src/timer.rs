//! Timers, and how a user writes one down.

use std::time::{Duration, SystemTime};

/// Longer is more likely a typing mistake.
const LONGEST: u64 = 99 * 3600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timer {
    pub id: String,
    pub due: SystemTime,
    /// What it is for. May be empty.
    pub text: String,
}

/// Runs timers. Errors are messages for the user.
pub trait TimerStore {
    /// The first to ring comes first.
    fn timers(&self) -> Vec<Timer>;
    fn start(&self, request: &Request) -> Result<Timer, String>;
    fn cancel(&self, id: &str) -> Result<(), String>;
    fn due(&self, when: When) -> SystemTime;
    /// The time of day, such as `14:30`.
    fn clock(&self, time: SystemTime) -> String;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    After(Duration),
    /// The next time the clock says this.
    At {
        hour: i8,
        minute: i8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub when: When,
    pub text: String,
}

impl Request {
    /// Reads `10m tea`, `1h30`, `90 seconds`, `14:30 call back` or just `10`,
    /// which means minutes.
    pub fn parse(input: &str) -> Option<Self> {
        let words: Vec<_> = input.split_whitespace().collect();
        let first = *words.first()?;
        let (when, used) = if let Some(when) = clock(first) {
            (when, 1)
        } else {
            let (seconds, used) = length(&words)?;
            if seconds == 0 || seconds > LONGEST {
                return None;
            }
            (When::After(Duration::from_secs(seconds)), used)
        };
        Some(Self {
            when,
            text: words[used..].join(" "),
        })
    }
}

fn clock(word: &str) -> Option<When> {
    let (hour, minute) = word.split_once(':')?;
    let is_number = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if !is_number(hour) || !is_number(minute) || minute.len() != 2 {
        return None;
    }
    let (hour, minute) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then_some(When::At { hour, minute })
}

/// The seconds the first words stand for, and how many words that took.
fn length(words: &[&str]) -> Option<(u64, usize)> {
    let first = words.first()?;
    if let Ok(number) = first.parse::<u32>() {
        let number = u64::from(number);
        return Some(match words.get(1).and_then(|word| unit(word)) {
            Some(unit) => (number * unit, 2),
            None => (number * 60, 1),
        });
    }
    let mut total = 0;
    let mut used = 0;
    for word in words {
        let Some(seconds) = parts(word) else { break };
        total += seconds;
        used += 1;
    }
    (used > 0).then_some((total, used))
}

/// Reads `1h30m`, or `1h30`.
fn parts(word: &str) -> Option<u64> {
    let mut rest = word;
    let mut total = 0;
    let mut last = 0;
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let number = u64::from(rest[..digits].parse::<u32>().ok()?);
        rest = &rest[digits..];
        let end = rest
            .find(|character: char| character.is_ascii_digit())
            .unwrap_or(rest.len());
        let size = match &rest[..end] {
            "" if last == 3600 => 60,
            name => unit(name)?,
        };
        total += number * size;
        last = size;
        rest = &rest[end..];
    }
    (last > 0).then_some(total)
}

fn unit(name: &str) -> Option<u64> {
    match name.to_lowercase().as_str() {
        "h" | "hr" | "hour" | "hours" => Some(3600),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1),
        _ => None,
    }
}

/// Such as `1:05:09` or `4:07`.
pub fn countdown(left: Duration) -> String {
    // Rounded up, so it starts full and ends at zero.
    let seconds = left.as_millis().div_ceil(1000);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(input: &str) -> Option<(u64, String)> {
        let request = Request::parse(input)?;
        match request.when {
            When::After(time) => Some((time.as_secs(), request.text)),
            When::At { .. } => None,
        }
    }

    #[test]
    fn a_length_can_be_written_in_many_ways() {
        for (input, expected, text) in [
            ("10m", 600, ""),
            ("10", 600, ""),
            ("10m tea  is ready", 600, "tea is ready"),
            ("10 tea", 600, "tea"),
            ("90 seconds eggs", 90, "eggs"),
            ("1h30", 5400, ""),
            ("1h 30m call", 5400, "call"),
            ("1H30M5S", 5405, ""),
            ("5min 3 eggs", 300, "3 eggs"),
        ] {
            assert_eq!(seconds(input), Some((expected, text.into())), "{input}");
        }
        for input in [
            "",
            "tea",
            "0m",
            "m",
            "10x",
            "100h",
            "30m5",
            "-5m",
            "99999999999m",
            "é",
        ] {
            assert_eq!(Request::parse(input), None, "{input}");
        }
    }

    #[test]
    fn a_time_of_day_is_not_a_length() {
        let request = Request::parse("14:30 call back").unwrap();
        let at = |hour, minute| When::At { hour, minute };
        assert_eq!(
            (request.when, request.text.as_str()),
            (at(14, 30), "call back")
        );
        assert_eq!(Request::parse("7:05").unwrap().when, at(7, 5));
        for input in ["24:00", "9:60", "9:5", ":30", "+9:30"] {
            assert_eq!(Request::parse(input), None, "{input}");
        }
    }

    #[test]
    fn a_countdown_starts_full() {
        assert_eq!(countdown(Duration::from_millis(59_100)), "1:00");
        assert_eq!(countdown(Duration::from_secs(3909)), "1:05:09");
        assert_eq!(countdown(Duration::ZERO), "0:00");
    }
}
