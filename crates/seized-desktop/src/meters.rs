//! Reads how busy the computer is, from the files Linux keeps about it.

use std::{
    collections::{HashMap, HashSet},
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

use desktop_core::meter::{Filled, Graphics, Meter, Program, Reading};
use rustix::process::{Pid, Signal, getuid, kill_process};

/// Without these there is no desktop any more.
const DESKTOP: [&str; 12] = [
    "systemd",
    "dbus-daemon",
    "dbus-broker",
    "dbus-broker-launch",
    "pipewire",
    "pipewire-pulse",
    "wireplumber",
    "Xwayland",
    "gnome-shell",
    "kwin_wayland",
    "sway",
    "seized-desktop",
];

/// How busy the processor is and how full the memory, which is quick to read.
#[derive(Default)]
pub struct Load {
    /// All time and the idle part of it.
    processor: (u64, u64),
    /// All time since the last look.
    passed: u64,
}

impl Load {
    /// The first time it tells how busy it was since the computer started.
    pub fn read(&mut self) -> (f32, Filled) {
        let processor = read("/proc/stat", times).unwrap_or_default();
        self.passed = processor.0.saturating_sub(self.processor.0).max(1);
        let idle = processor.1.saturating_sub(self.processor.1) as f32;
        self.processor = processor;
        let busy = (1.0 - idle / self.passed as f32).clamp(0.0, 1.0);
        let memory = read("/proc/meminfo", memory).unwrap_or_default();
        (busy, memory)
    }
}

#[derive(Default)]
pub struct Meters {
    last: Option<Instant>,
    load: Load,
    network: (u64, u64),
    /// By process: the time it used.
    processes: HashMap<i32, u64>,
    graphics: Option<Card>,
}

enum Card {
    /// With the folder that tells whether it is asleep.
    Nvidia(PathBuf),
    /// With the folder that has its meters.
    Amd(PathBuf),
}

struct Process {
    id: i32,
    name: String,
    time: u64,
    memory: u64,
    is_mine: bool,
}

impl Meters {
    pub fn new() -> Self {
        Self {
            graphics: card(),
            ..Self::default()
        }
    }
}

impl Meter for Meters {
    fn read(&mut self) -> Reading {
        let now = Instant::now();
        let seconds = self
            .last
            .replace(now)
            .map(|last| (now - last).as_secs_f64());
        let per_second = |new: u64, old: u64| {
            let seconds = seconds.unwrap_or(f64::INFINITY).max(0.01);
            (new.saturating_sub(old) as f64 / seconds) as u64
        };

        let (busy, memory) = self.load.read();
        let all = self.load.passed as f32;

        let network = read("/proc/net/dev", traffic).unwrap_or_default();
        let received = per_second(network.0, self.network.0);
        let sent = per_second(network.1, self.network.1);
        self.network = network;

        let found = processes();
        let mut programs: HashMap<String, Program> = HashMap::new();
        for process in &found {
            let before = self.processes.get(&process.id);
            let used = before.map_or(0, |before| process.time.saturating_sub(*before));
            let program = programs
                .entry(process.name.clone())
                .or_insert_with(|| Program {
                    name: process.name.clone(),
                    can_stop: !is_desktop(&process.name),
                    ..Program::default()
                });
            program.processes += 1;
            program.memory += process.memory;
            program.can_stop &= process.is_mine;
            if seconds.is_some() {
                program.processor += used as f32 / all;
            }
        }
        self.processes = found.iter().map(|one| (one.id, one.time)).collect();

        Reading {
            processor: seconds.map_or(0.0, |_| busy),
            heat: heat(),
            memory,
            graphics: self.graphics.as_ref().and_then(Card::read),
            received,
            sent,
            programs: programs.into_values().collect(),
        }
    }
}

/// Asks every process of a program of this user to end, or ends it.
pub fn stop(name: &str, force: bool) -> Result<(), String> {
    if is_desktop(name) {
        return Err(format!("Your desktop needs {name}"));
    }
    let signal = if force { Signal::KILL } else { Signal::TERM };
    let mut result = Err(format!("{name} has ended already"));
    for process in processes() {
        if process.name == name
            && process.is_mine
            && let Some(id) = Pid::from_raw(process.id)
        {
            match kill_process(id, signal) {
                Ok(()) | Err(rustix::io::Errno::SRCH) => result = Ok(()),
                Err(error) => return Err(format!("{name} cannot be stopped: {error}")),
            }
        }
    }
    result
}

/// A program called `name` that the process `above` started, or one that it
/// started did.
pub fn started_below(above: i32, name: &str) -> Option<i32> {
    let is_below = |mut id: i32| {
        while let Some(parent) = started_by(id) {
            if parent == above {
                return true;
            }
            id = parent;
        }
        false
    };
    let mut all = processes().into_iter();
    all.find(|one| one.name == name && is_below(one.id))
        .map(|one| one.id)
}

/// The programs of this user called `name` that one called `parent` started.
pub fn children(parent: &str, name: &str) -> Vec<Pid> {
    let all = processes();
    let parents: Vec<i32> = all
        .iter()
        .filter(|one| one.name == parent && one.is_mine)
        .map(|one| one.id)
        .collect();
    let children = all.iter().filter(|one| {
        one.name == name
            && one.is_mine
            && started_by(one.id).is_some_and(|id| parents.contains(&id))
    });
    children.filter_map(|one| Pid::from_raw(one.id)).collect()
}

fn started_by(id: i32) -> Option<i32> {
    let stat = fs::read_to_string(format!("/proc/{id}/stat")).ok()?;
    let (_, rest) = stat.rsplit_once(')')?;
    rest.split_whitespace().nth(1)?.parse().ok()
}

fn is_desktop(name: &str) -> bool {
    name.starts_with("cosmic-") || name.starts_with("xdg-") || DESKTOP.contains(&name)
}

fn read<T>(path: &str, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
    parse(&fs::read_to_string(path).ok()?)
}

/// All time and the idle part of it, from `/proc/stat`.
fn times(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().next()?.strip_prefix("cpu ")?;
    // Time of guests is in the first two already.
    let times: Vec<u64> = line
        .split_whitespace()
        .take(8)
        .filter_map(|time| time.parse().ok())
        .collect();
    let idle = times.get(3)? + times.get(4)?;
    Some((times.iter().sum(), idle))
}

/// What was received and sent, except inside the computer.
fn traffic(dev: &str) -> Option<(u64, u64)> {
    let lines = dev.lines().skip(2);
    let all = lines.filter_map(|line| {
        let (name, numbers) = line.split_once(':')?;
        let name = name.trim();
        // The same bytes pass a real connection too.
        let is_inside = ["lo", "docker", "veth", "br-", "virbr", "tun", "tap", "wg"];
        if is_inside.iter().any(|start| name.starts_with(start)) {
            return None;
        }
        let numbers: Vec<&str> = numbers.split_whitespace().collect();
        let number = |at: usize| numbers.get(at)?.parse::<u64>().ok();
        Some((number(0)?, number(8)?))
    });
    Some(all.fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1)))
}

fn memory(info: &str) -> Option<Filled> {
    let bytes = |name: &str| {
        let line = info.lines().find_map(|line| line.strip_prefix(name))?;
        Some(line.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
    };
    let size = bytes("MemTotal:")?;
    Some(Filled {
        used: size.saturating_sub(bytes("MemAvailable:")?),
        size,
    })
}

fn processes() -> Vec<Process> {
    let page = rustix::param::page_size() as u64;
    let mine = getuid().as_raw();
    let entries = fs::read_dir("/proc").into_iter().flatten().flatten();
    let processes = entries.filter_map(|entry| {
        let id: i32 = entry.file_name().to_str()?.parse().ok()?;
        let folder = entry.path();
        let stat = fs::read_to_string(folder.join("stat")).ok()?;
        let (short, time) = name_and_time(&stat)?;
        let sizes = fs::read_to_string(folder.join("statm")).ok()?;
        let mut sizes = sizes.split_whitespace().skip(1);
        let mut size = || sizes.next()?.parse::<u64>().ok();
        // What it shares with others would count more than once.
        let memory = size()?.saturating_sub(size()?) * page;
        let full = fs::read_link(folder.join("exe")).ok();
        let full = full.as_deref().and_then(Path::file_name);
        let full = full.map(|name| name.to_string_lossy().replace(" (deleted)", ""));
        // The system's own threads have neither.
        if full.is_none() && memory == 0 {
            return None;
        }
        Some(Process {
            id,
            name: full.unwrap_or(short),
            time,
            memory,
            is_mine: entry.metadata().ok()?.uid() == mine,
        })
    });
    processes.collect()
}

/// From `/proc/…/stat`. The name is between brackets, and may have brackets in it.
fn name_and_time(stat: &str) -> Option<(String, u64)> {
    let (start, rest) = stat.rsplit_once(')')?;
    let (_, name) = start.split_once('(')?;
    let mut numbers = rest.split_whitespace().skip(11);
    let mut time = || numbers.next()?.parse::<u64>().ok();
    Some((name.to_owned(), time()? + time()?))
}

/// The temperature of the processor.
fn heat() -> Option<f32> {
    let folders = fs::read_dir("/sys/class/hwmon").ok()?;
    folders.flatten().find_map(|entry| {
        let folder = entry.path();
        let name = fs::read_to_string(folder.join("name")).ok()?;
        if !["coretemp", "k10temp", "zenpower"].contains(&name.trim()) {
            return None;
        }
        number(&folder.join("temp1_input")).map(|heat| heat as f32 / 1000.0)
    })
}

fn number(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn card() -> Option<Card> {
    let entries = fs::read_dir("/sys/class/drm").ok()?;
    let mut seen = HashSet::new();
    let devices = entries.flatten().filter_map(|entry| {
        let device = entry.path().join("device").canonicalize().ok()?;
        seen.insert(device.clone()).then_some(device)
    });
    devices.into_iter().find_map(|device| {
        let vendor = fs::read_to_string(device.join("vendor")).ok()?;
        match vendor.trim() {
            "0x10de" => Some(Card::Nvidia(device)),
            "0x1002" if device.join("gpu_busy_percent").exists() => Some(Card::Amd(device)),
            _ => None,
        }
    })
}

impl Card {
    fn read(&self) -> Option<Graphics> {
        match self {
            Self::Nvidia(device) => {
                let power = fs::read_to_string(device.join("power/runtime_status"));
                if power.is_ok_and(|power| power.trim() == "suspended") {
                    return Some(Graphics::Asleep);
                }
                let output = Command::new("nvidia-smi")
                    .args([
                        "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu",
                        "--format=csv,noheader,nounits",
                    ])
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output()
                    .ok()?;
                nvidia(&String::from_utf8_lossy(&output.stdout))
            }
            Self::Amd(device) => {
                let memory = Filled {
                    used: number(&device.join("mem_info_vram_used")).unwrap_or_default(),
                    size: number(&device.join("mem_info_vram_total")).unwrap_or_default(),
                };
                Some(Graphics::Awake {
                    busy: number(&device.join("gpu_busy_percent"))? as f32 / 100.0,
                    memory: (memory.size > 0).then_some(memory),
                    heat: None,
                })
            }
        }
    }
}

fn nvidia(line: &str) -> Option<Graphics> {
    const MIB: u64 = 1 << 20;
    let mut numbers = line
        .lines()
        .next()?
        .split(',')
        .map(|one| one.trim().parse().ok());
    let mut next = || -> Option<u64> { numbers.next()? };
    let busy = next()? as f32 / 100.0;
    let memory = next().zip(next()).map(|(used, size)| Filled {
        used: used * MIB,
        size: size * MIB,
    });
    let heat = next().map(|heat| heat as f32);
    Some(Graphics::Awake { busy, memory, heat })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_linux_are_understood() {
        let stat = "cpu  10 2 8 70 10 0 0 0 5 5\ncpu0 1 1 1 1 1\n";
        assert_eq!(times(stat), Some((100, 80)));
        let dev = "Inter-|\n face |\n    lo: 9 0 0 0 0 0 0 0 9 0\nwlan0: 50 1 0 0 0 0 0 0 7 1\n";
        assert_eq!(traffic(dev), Some((50, 7)));
        let info = "MemTotal:   100 kB\nMemFree:  1 kB\nMemAvailable:  40 kB\n";
        let expected = Filled {
            used: 61_440,
            size: 102_400,
        };
        assert_eq!(memory(info), Some(expected));
        let stat = "7 (a) b) S 1 7 7 0 -1 4 1 1 1 1 30 12 0 0 20";
        assert_eq!(name_and_time(stat), Some(("a) b".into(), 42)));
        let expected = Graphics::Awake {
            busy: 0.25,
            memory: Some(Filled {
                used: 1 << 20,
                size: 8 << 20,
            }),
            heat: Some(56.0),
        };
        assert_eq!(nvidia("25, 1, 8, 56\n"), Some(expected));
    }

    #[test]
    fn this_test_is_among_the_programs() {
        let mut meters = Meters::default();
        let first = meters.read();
        assert!(first.programs.iter().all(|one| one.processor == 0.0));
        assert!(first.memory.size > 0);
        let me = std::env::current_exe().unwrap();
        let me = me.file_name().unwrap().to_string_lossy().into_owned();
        assert!(first.programs.iter().any(|one| one.name == me));
        assert!(stop("cosmic-comp", true).is_err());
    }
}
