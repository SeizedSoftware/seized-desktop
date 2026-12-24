//! Searches the web with SearXNG, which asks several search engines and needs no
//! account. It runs in a container that only this computer can reach.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde::Deserialize;

use crate::{ResearchError, curl};

const IMAGE: &str = "searxng/searxng:latest";
const CONTAINER: &str = "seized-desktop-search";

#[derive(Debug, Clone, Deserialize)]
pub struct Hit {
    pub title: String,
    pub url: String,
    /// What the search engine shows of the page.
    #[serde(default)]
    pub content: Option<String>,
}

#[derive(Deserialize)]
struct Hits {
    results: Vec<Hit>,
}

/// The search engine. It ends with this.
pub struct Finder {
    port: u16,
}

impl Finder {
    /// Keeps its settings in `folder`.
    pub fn start(folder: &Path, secret: &str) -> Result<Self, ResearchError> {
        let port = free_port().map_err(|error| ResearchError::Start("the search", error))?;
        let settings =
            settings(folder, secret).map_err(|error| ResearchError::Start("the search", error))?;
        // One that a crash left behind.
        remove();
        let output = Command::new("docker")
            .args(["run", "--detach", "--rm", "--name", CONTAINER])
            .args(["--publish", &format!("127.0.0.1:{port}:8080")])
            .arg("--volume")
            .arg(format!(
                "{}:/etc/searxng/settings.yml:ro",
                settings.display()
            ))
            .args(["--pull", "never", IMAGE])
            .stdin(Stdio::null())
            .output()
            .map_err(|error| ResearchError::Docker(error.to_string()))?;
        if !output.status.success() {
            let problem = String::from_utf8_lossy(&output.stderr);
            let problem = problem.lines().next().unwrap_or_default();
            return Err(ResearchError::Docker(problem.to_owned()));
        }
        Ok(Self { port })
    }

    /// Until it answers.
    pub fn wait(&self) -> Result<(), ResearchError> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(30) {
            if curl::local(&format!("http://127.0.0.1:{}/healthz", self.port), 2).is_ok() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(150));
        }
        Err(ResearchError::Slow("the search"))
    }

    pub fn find(&self, words: &str) -> Result<Vec<Hit>, ResearchError> {
        let words = escape(words);
        let url = format!(
            "http://127.0.0.1:{}/search?format=json&q={words}",
            self.port
        );
        let hits: Hits =
            serde_json::from_str(&curl::local(&url, 10)?).map_err(|_| ResearchError::Search)?;
        Ok(hits.results)
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        remove();
    }
}

fn remove() {
    // It fails when there is none.
    let _ = Command::new("docker")
        .args(["rm", "--force", CONTAINER])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn settings(folder: &Path, secret: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let path = folder.join("searxng.yml");
    // DuckDuckGo answers with a puzzle for people, which only costs time.
    let text = format!(
        "use_default_settings:\n  engines:\n    remove: [duckduckgo]\n\
         server:\n  secret_key: \"{secret}\"\n  limiter: false\n\
         search:\n  formats: [html, json]\n\
         outgoing:\n  request_timeout: 2.5\n"
    );
    fs::write(&path, text)?;
    Ok(path)
}

pub fn free_port() -> io::Result<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port())
}

fn escape(text: &str) -> String {
    let letters = text.bytes().map(|byte| {
        if byte.is_ascii_alphanumeric() {
            char::from(byte).to_string()
        } else {
            format!("%{byte:02X}")
        }
    });
    letters.collect()
}
