//! Requests over HTTP, through the program `curl`.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

use crate::ResearchError;

/// Never more of a page than this.
const LONGEST: u64 = 4_000_000;
const MOST_REDIRECTS: usize = 5;

fn curl() -> Command {
    let mut command = Command::new("curl");
    command
        // Not the user's own settings.
        .args(["--disable", "--silent", "--show-error", "--globoff"])
        .args(["--noproxy", "*", "--proto", "=http,https"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn cannot_start(error: std::io::Error) -> ResearchError {
    ResearchError::Start("curl", error)
}

/// Asks a server on this computer.
pub fn local(url: &str, seconds: u32) -> Result<String, ResearchError> {
    let output = curl()
        .args(["--fail", "--max-time", &seconds.to_string(), "--url", url])
        .output()
        .map_err(cannot_start)?;
    if !output.status.success() {
        let problem = String::from_utf8_lossy(&output.stderr);
        return Err(ResearchError::Network(problem.trim().to_owned()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Sends JSON to a server on this computer, and gives each line of the answer as
/// soon as it is there.
pub fn stream(
    url: &str,
    key: &str,
    body: &str,
    stop: &AtomicBool,
    mut line: impl FnMut(&str),
) -> Result<(), ResearchError> {
    let mut child = curl()
        .args(["--no-buffer", "--fail-with-body", "--header"])
        .arg(format!("Authorization: Bearer {key}"))
        .args(["--header", "Content-Type: application/json"])
        .args(["--data-binary", "@-", "--url", url])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(cannot_start)?;
    if let Some(mut input) = child.stdin.take() {
        // When it fails, curl ends and tells why.
        let _ = input.write_all(body.as_bytes());
    }
    let mut last = String::new();
    if let Some(output) = child.stdout.take() {
        for one in BufReader::new(output).lines() {
            if stop.load(Ordering::Relaxed) {
                end(&mut child);
                return Err(ResearchError::Stopped);
            }
            let Ok(one) = one else { break };
            line(&one);
            last = one;
        }
    }
    match child.wait() {
        Ok(status) if status.success() => Ok(()),
        _ => Err(ResearchError::Model(last.chars().take(200).collect())),
    }
}

fn end(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

pub struct Page {
    pub kind: String,
    pub body: Vec<u8>,
}

/// Gets a page from the internet, and never something from the user's own
/// network, whatever a search result or another page points to.
pub fn page(url: &str) -> Option<Page> {
    let mut url = url.to_owned();
    for _ in 0..MOST_REDIRECTS {
        let (host, port) = host(&url)?;
        let address = (host.as_str(), port)
            .to_socket_addrs()
            .ok()?
            .find(|address| is_public(address.ip()))?;
        let child = curl()
            .args(["--compressed", "--max-time", "5", "--connect-timeout", "2"])
            .args(["--max-filesize", &LONGEST.to_string()])
            .args([
                "--user-agent",
                "Mozilla/5.0 (X11; Linux x86_64) Seized Desktop",
            ])
            .args(["--header", "Accept: text/html,text/plain,application/pdf"])
            // To the address that was checked, and not to what it is a moment later.
            .args(["--resolve", &pinned(&host, port, address)])
            .args([
                "--write-out",
                "\n%{http_code}\t%{content_type}\t%{redirect_url}",
            ])
            .args(["--url", &url])
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut child = child;
        let mut body = Vec::new();
        // A compressed page can be much larger than what was sent.
        let read = child.stdout.take()?.take(LONGEST).read_to_end(&mut body);
        end_quietly(&mut child);
        read.ok()?;
        let at = body.iter().rposition(|byte| *byte == b'\n')?;
        let about = String::from_utf8_lossy(&body[at + 1..]).into_owned();
        let mut about = about.split('\t');
        let status: u16 = about.next()?.parse().ok()?;
        let kind = about.next()?.to_lowercase();
        let next = about.next()?;
        if (300..400).contains(&status) && !next.is_empty() {
            url = next.to_owned();
            continue;
        }
        body.truncate(at);
        return (status == 200).then_some(Page { kind, body });
    }
    None
}

/// It may still be sending what is too much.
fn end_quietly(child: &mut Child) {
    if !matches!(child.try_wait(), Ok(Some(_))) {
        end(child);
    }
}

fn pinned(host: &str, port: u16, address: SocketAddr) -> String {
    match address.ip() {
        IpAddr::V4(address) => format!("{host}:{port}:{address}"),
        IpAddr::V6(address) => format!("{host}:{port}:[{address}]"),
    }
}

/// The host and the port of an address. `None` for one that is unusual.
pub fn host(url: &str) -> Option<(String, u16)> {
    let (rest, usual) = match url.split_once("://")? {
        ("https", rest) => (rest, 443),
        ("http", rest) => (rest, 80),
        _ => return None,
    };
    let host = rest.split(['/', '?', '#', '\\']).next()?;
    if host.is_empty() || host.contains(['@', '[', '%']) || url.contains(char::is_whitespace) {
        return None;
    }
    Some(match host.split_once(':') {
        Some((host, port)) => (host.to_lowercase(), port.parse().ok()?),
        None => (host.to_lowercase(), usual),
    })
}

fn is_public(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(address) => {
            let [first, second, ..] = address.octets();
            let is_shared = first == 100 && (64..128).contains(&second);
            !(address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_multicast()
                || is_shared
                || first == 0
                || first >= 240)
        }
        // Everything that is given out until now starts with 2 or 3.
        IpAddr::V6(address) => address.segments()[0] & 0xe000 == 0x2000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_internet_is_visited() {
        for inside in [
            "127.0.0.1",
            "10.0.0.2",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(!is_public(inside.parse().unwrap()), "{inside}");
        }
        for outside in ["1.1.1.1", "2606:4700::1111"] {
            assert!(is_public(outside.parse().unwrap()), "{outside}");
        }
        assert!(page("http://127.0.0.1:1/").is_none());
        assert!(page("http://localhost/").is_none());
    }

    #[test]
    fn the_host_is_found() {
        let host = |url| host(url);
        assert_eq!(host("https://A.org/b:c"), Some(("a.org".into(), 443)));
        assert_eq!(host("http://a.org:81?x"), Some(("a.org".into(), 81)));
        assert_eq!(host("file:///etc/passwd"), None);
        assert_eq!(host("https://a.org@b.org/"), None);
    }
}
