//! The model, in the server of llama.cpp. Only this program can use it, and it
//! ends with this.

use std::{
    ffi::OsStr,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Mutex, PoisonError, atomic::AtomicBool},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{ResearchError, curl, search::free_port};

const NAME: &str = "the model";

/// How many tokens fit: the sources, the questions and the answers.
const ROOM: u32 = 16_384;

pub struct Model {
    child: Mutex<Child>,
    port: u16,
    key: String,
}

/// Who says something, and what.
pub type Line = (&'static str, String);

impl Model {
    /// With the largest model in `models`, unless `file` is given. `server` is the
    /// program of llama.cpp.
    ///
    /// Call this from a thread that stays, as the server ends with it.
    pub fn start(
        server: &Path,
        models: &Path,
        file: Option<&Path>,
        key: &str,
    ) -> Result<Self, ResearchError> {
        let file = file.map(Path::to_path_buf).or_else(|| largest(models));
        let file = file.ok_or_else(|| ResearchError::NoModel(models.display().to_string()))?;
        let failed = |error| ResearchError::Start(NAME, error);
        let port = free_port().map_err(failed)?;
        let child = tied(server)
            .arg("--model")
            .arg(file)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["--ctx-size", &ROOM.to_string(), "--parallel", "1"])
            .args(["--gpu-layers", "99", "--no-webui", "--log-verbosity", "1"])
            // Thinking first would take longer than the rest together.
            .args(["--reasoning-budget", "0"])
            // Not in the arguments, which every program can read.
            .env("LLAMA_API_KEY", key)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        Ok(Self {
            child: Mutex::new(child),
            port,
            key: key.to_owned(),
        })
    }

    /// Until it can be asked something.
    pub fn wait(&self) -> Result<(), ResearchError> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(120) {
            if curl::local(&self.url("/health"), 2).is_ok() {
                return Ok(());
            }
            let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
            if matches!(child.try_wait(), Ok(Some(_))) {
                let mut words = String::new();
                if let Some(mut errors) = child.stderr.take() {
                    let _ = errors.read_to_string(&mut words);
                }
                let last = words.lines().rfind(|line| !line.trim().is_empty());
                return Err(ResearchError::Ended(NAME, last.unwrap_or("").to_owned()));
            }
            drop(child);
            thread::sleep(Duration::from_millis(80));
        }
        Err(ResearchError::Slow(NAME))
    }

    /// Writes an answer, a piece at a time. Gives the tokens per second.
    pub fn write(
        &self,
        lines: &[Line],
        most: u32,
        stop: &AtomicBool,
        mut piece: impl FnMut(&str),
    ) -> Result<f32, ResearchError> {
        let body = request(lines, most, true);
        let mut pace = 0.0;
        let mut start = Some(String::new());
        curl::stream(
            &self.url("/v1/chat/completions"),
            &self.key,
            &body.to_string(),
            stop,
            |line| {
                let Some(data) = line.strip_prefix("data: ") else {
                    return;
                };
                let Ok(data) = serde_json::from_str::<Value>(data) else {
                    return;
                };
                if let Some(text) = data["choices"][0]["delta"]["content"].as_str() {
                    match &mut start {
                        None => piece(text),
                        Some(begin) => {
                            begin.push_str(text);
                            if let Some(answer) = without_thoughts(begin) {
                                piece(answer);
                                start = None;
                            }
                        }
                    }
                }
                if let Some(speed) = data["timings"]["predicted_per_second"].as_f64() {
                    pace = speed as f32;
                }
            },
        )?;
        // An answer so short that it could still have been the mark.
        if let Some(begin) = start {
            piece(begin.trim());
        }
        Ok(pace)
    }

    /// What to search for.
    pub fn searches(
        &self,
        lines: &[Line],
        most: usize,
        stop: &AtomicBool,
    ) -> Result<Vec<String>, ResearchError> {
        let mut body = request(lines, 160, false);
        body["response_format"] = json!({
            "type": "json_schema",
            "json_schema": { "name": "searches", "schema": {
                "type": "object",
                "properties": { "searches": {
                    "type": "array", "minItems": 1, "maxItems": most,
                    "items": { "type": "string", "maxLength": 90 },
                } },
                "required": ["searches"],
            } },
        });
        let mut answer = String::new();
        let url = self.url("/v1/chat/completions");
        curl::stream(&url, &self.key, &body.to_string(), stop, |line| {
            answer.push_str(line)
        })?;
        let answer: Value = serde_json::from_str(&answer).unwrap_or_default();
        let content = answer["choices"][0]["message"]["content"].as_str();
        let content: Value = serde_json::from_str(content.unwrap_or_default()).unwrap_or_default();
        let searches = content["searches"].as_array().into_iter().flatten();
        Ok(searches
            .filter_map(|one| one.as_str().map(str::to_owned))
            .collect())
    }

    /// Gives the memory of the graphics card back.
    pub fn stop(&self) {
        let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = child.kill();
        let _ = child.wait();
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        self.stop();
    }
}

fn request(lines: &[Line], most: u32, stream: bool) -> Value {
    let messages: Vec<_> = lines
        .iter()
        .map(|(role, content)| json!({ "role": role, "content": content }))
        .collect();
    json!({
        "messages": messages,
        "stream": stream,
        "max_tokens": most,
        "temperature": 0.2,
        "repeat_penalty": 1.05,
        "cache_prompt": true,
    })
}

/// Some models still mark where they would have thought. `None` until it is clear
/// what comes.
fn without_thoughts(begin: &str) -> Option<&str> {
    const START: &str = "<think>";
    const END: &str = "</think>";
    let text = begin.trim_start();
    if let Some(thoughts) = text.strip_prefix(START) {
        let (_, answer) = thoughts.split_once(END)?;
        let answer = answer.trim_start();
        return (!answer.is_empty()).then_some(answer);
    }
    (!START.starts_with(text)).then_some(text)
}

/// A command that ends when this program does, even after a crash. Otherwise the
/// model would keep the memory of the graphics card.
fn tied(server: &Path) -> Command {
    const SETPRIV: &str = "/usr/bin/setpriv";
    if Path::new(SETPRIV).exists() {
        let mut command = Command::new(SETPRIV);
        command.args(["--pdeathsig", "KILL"]).arg(server);
        command
    } else {
        Command::new(server)
    }
}

fn largest(folder: &Path) -> Option<PathBuf> {
    let files = fs::read_dir(folder).ok()?.flatten().map(|file| file.path());
    let models = files.filter(|path| path.extension() == Some(OsStr::new("gguf")));
    models.max_by_key(|path| path.metadata().map_or(0, |about| about.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_of_thinking_is_left_out() {
        for unclear in [
            "",
            "\n",
            "<thi",
            "<think>",
            "<think>a",
            "<think>a</think>\n",
        ] {
            assert_eq!(without_thoughts(unclear), None, "{unclear}");
        }
        assert_eq!(without_thoughts("\n<think></think>\nYes"), Some("Yes"));
        assert_eq!(without_thoughts("<b>"), Some("<b>"));
    }
}
