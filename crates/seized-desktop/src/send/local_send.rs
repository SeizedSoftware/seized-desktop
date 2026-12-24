//! The LocalSend protocol, version 2, as the side that sends.
//!
//! Phones use HTTPS with a certificate they made themselves, so nobody can vouch
//! for it. `curl` does that part, as no library here speaks TLS.

use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Seek, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use desktop_core::send::Progress;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::Parcel;

pub const PORT: u16 = 53317;

/// What devices tell about themselves.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    pub alias: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub device_model: Option<String>,
    #[serde(default)]
    pub device_type: Option<String>,
    #[serde(default)]
    pub fingerprint: String,
    #[serde(default = "usual_port")]
    pub port: u16,
    #[serde(default = "usual_protocol")]
    pub protocol: String,
    /// True in a call for others, false in an answer to one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announce: Option<bool>,
}

fn usual_port() -> u16 {
    PORT
}

fn usual_protocol() -> String {
    "https".to_owned()
}

impl About {
    pub fn me(fingerprint: String) -> Self {
        let name = rustix::system::uname();
        let name = name.nodename().to_string_lossy().into_owned();
        Self {
            alias: if name.is_empty() {
                "Seized Desktop".into()
            } else {
                name
            },
            version: "2.0".to_owned(),
            device_model: Some("Seized Desktop".to_owned()),
            device_type: Some("desktop".to_owned()),
            fingerprint,
            port: PORT,
            protocol: "http".to_owned(),
            announce: None,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accepted {
    session_id: String,
    /// The token for each file. The others are not wanted.
    files: HashMap<String, String>,
}

/// Offers the files to the device at this address, and brings what it accepts.
pub fn send(
    device: &str,
    code: Option<&str>,
    about: &About,
    parcels: &[Parcel],
    stop: &AtomicBool,
    report: impl Fn(Progress),
) {
    report(Progress::Asking);
    let result = deliver(device, code, about, parcels, stop, &report);
    report(result.unwrap_or_else(Progress::Failed));
}

fn deliver(
    device: &str,
    code: Option<&str>,
    about: &About,
    parcels: &[Parcel],
    stop: &AtomicBool,
    report: &impl Fn(Progress),
) -> Result<Progress, String> {
    let api = format!("{device}/api/localsend/v2");
    let query = code.map_or(String::new(), |code| format!("?pin={}", escape(code)));
    let body = Body::Text(request(about, parcels).to_string());
    let (status, answer) = post(&format!("{api}/prepare-upload{query}"), body, stop, &|_| {})?;
    match status {
        200 => {}
        204 => return Ok(Progress::Done),
        401 => return Ok(Progress::NeedsCode(code.is_some())),
        403 => return Err("The files were not accepted".to_owned()),
        409 => return Err("It is busy with other files".to_owned()),
        429 => return Err("It was asked too often. Wait a little".to_owned()),
        status => return Err(format!("It answered with error {status}")),
    }
    let accepted: Accepted =
        serde_json::from_str(&answer).map_err(|_| "It gave a strange answer".to_owned())?;
    let session = escape(&accepted.session_id);
    let wanted: Vec<_> = parcels
        .iter()
        .enumerate()
        .filter_map(|(id, parcel)| Some((id, parcel, accepted.files.get(&id.to_string())?)))
        .collect();
    let all: u64 = wanted.iter().map(|(_, parcel, _)| parcel.size).sum();
    let mut before = 0;
    let mut bring = || {
        for (id, parcel, token) in &wanted {
            let url = format!(
                "{api}/upload?sessionId={session}&fileId={id}&token={}",
                escape(token)
            );
            let file =
                File::open(&parcel.path).map_err(|_| format!("{} cannot be read", parcel.name))?;
            let part = |sent| ((before + sent) as f64 / all.max(1) as f64) as f32;
            let body = Body::File(file, parcel.size);
            let (status, _) = post(&url, body, stop, &|sent| {
                report(Progress::Sending(part(sent)));
            })?;
            if !(200..300).contains(&status) {
                return Err(format!("{} was not received", parcel.name));
            }
            before += parcel.size;
        }
        Ok(Progress::Done)
    };
    let result = bring();
    if result.is_err() {
        // So that the phone does not wait. It may be gone already.
        let url = format!("{api}/cancel?sessionId={session}");
        let _ = post(
            &url,
            Body::Text(String::new()),
            &AtomicBool::new(false),
            &|_| {},
        );
    }
    result
}

fn request(about: &About, parcels: &[Parcel]) -> Value {
    let files = parcels.iter().enumerate().map(|(id, parcel)| {
        let id = id.to_string();
        let file = json!({
            "id": id,
            "fileName": parcel.name,
            "size": parcel.size,
            "fileType": kind(&parcel.path),
        });
        (id, file)
    });
    json!({ "info": about, "files": files.collect::<serde_json::Map<_, _>>() })
}

/// Phones put pictures and videos between the others by this.
fn kind(path: &Path) -> &'static str {
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    match extension.to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "heic" => "image/heic",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "pdf" => "application/pdf",
        "txt" | "md" => "text/plain",
        "apk" => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
}

enum Body {
    Text(String),
    /// With how many bytes it has.
    File(File, u64),
}

/// Gives the status and the answer.
fn post(
    url: &str,
    body: Body,
    stop: &AtomicBool,
    sent: &dyn Fn(u64),
) -> Result<(u16, String), String> {
    let length = match &body {
        Body::Text(text) => text.len() as u64,
        Body::File(_, size) => *size,
    };
    let mut command = Command::new("curl");
    command
        // Not the user's own settings, nor a proxy: the device is nearby.
        .args(["--disable", "--silent", "--globoff", "--noproxy", "*"])
        .args(["--http1.1", "--insecure", "--connect-timeout", "6"])
        // A phone that went away, and not one where somebody has to choose.
        .args(["--keepalive-time", "10", "--max-filesize", "1000000"])
        .args(["--request", "POST", "--upload-file", "-"])
        .args(["--header", &format!("Content-Length: {length}")])
        .args(["--header", "Transfer-Encoding:", "--header", "Expect:"])
        .args(["--header", "Content-Type: application/json"])
        .args(["--write-out", "\n%{http_code}", "--url", url])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let no_curl = |error: io::Error| match error.kind() {
        io::ErrorKind::NotFound => "This needs the program curl".to_owned(),
        _ => format!("curl does not start: {error}"),
    };
    let (mut child, mut watched) = match body {
        Body::Text(text) => {
            let mut child = command.stdin(Stdio::piped()).spawn().map_err(no_curl)?;
            if let Some(mut input) = child.stdin.take() {
                // When it fails, curl ends and tells why.
                let _ = input.write_all(text.as_bytes());
            }
            (child, None)
        }
        Body::File(file, _) => {
            // Both have the same place in the file, so this tells how far it is.
            let watched = file.try_clone().map_err(|error| error.to_string())?;
            let child = command.stdin(file).spawn().map_err(no_curl)?;
            (child, Some(watched))
        }
    };
    let finished = loop {
        match child.try_wait() {
            Ok(Some(_)) => break true,
            Ok(None) if !stop.load(Ordering::Relaxed) => {}
            _ => break false,
        }
        if let Some(Ok(place)) = watched.as_mut().map(Seek::stream_position) {
            sent(place);
        }
        thread::sleep(Duration::from_millis(60));
    };
    if !finished {
        end(&mut child);
        return Err("It was stopped".to_owned());
    }
    let mut answer = String::new();
    if let Some(output) = child.stdout.as_mut() {
        output
            .read_to_string(&mut answer)
            .map_err(|error| error.to_string())?;
    }
    let (answer, status) = answer.rsplit_once('\n').unwrap_or_default();
    match status.parse() {
        Ok(0) | Err(_) => Err("It does not answer".to_owned()),
        Ok(status) => Ok((status, answer.to_owned())),
    }
}

fn end(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// For in an address.
pub fn escape(text: &str) -> String {
    let mut escaped = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            escaped.push(char::from(byte));
        } else {
            escaped.push_str(&format!("%{byte:02X}"));
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        sync::Mutex,
    };

    use super::*;

    /// The first line and the body.
    type Received = (String, Vec<u8>);

    /// Answers requests like a phone, and gives what it received.
    fn phone(answers: Vec<&'static str>) -> (String, thread::JoinHandle<Vec<Received>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let received = thread::spawn(move || {
            let mut received = Vec::new();
            for answer in answers {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let (mut first, mut length) = (String::new(), 0);
                reader.read_line(&mut first).unwrap();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if let Some(value) = line.strip_prefix("Content-Length: ") {
                        length = value.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                reader.get_mut().write_all(answer.as_bytes()).unwrap();
                received.push((first, body));
            }
            received
        });
        (address, received)
    }

    fn try_to_send(answers: Vec<&'static str>) -> (Vec<Progress>, Vec<Received>) {
        let name = format!(
            "seized-desktop send {} {}.txt",
            std::process::id(),
            answers.len()
        );
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, b"hello phone").unwrap();
        let parcels = [Parcel::new(path.clone()).unwrap()];
        let (address, received) = phone(answers);
        let told = Mutex::new(Vec::new());
        let about = About::me("me".into());
        let stop = AtomicBool::new(false);
        send(&address, Some("1&2"), &about, &parcels, &stop, |progress| {
            told.lock().unwrap().push(progress);
        });
        std::fs::remove_file(path).unwrap();
        (told.into_inner().unwrap(), received.join().unwrap())
    }

    #[test]
    fn a_file_arrives_whole() {
        let body = r#"{"sessionId":"a b","files":{"0":"t/k"}}"#;
        let accepted = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let ok = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
        let (told, received) = try_to_send(vec![accepted.leak(), ok]);
        assert_eq!(told.first(), Some(&Progress::Asking));
        assert_eq!(told.last(), Some(&Progress::Done));
        assert!(received[0].0.contains("/prepare-upload?pin=1%262 "));
        let asked: Value = serde_json::from_slice(&received[0].1).unwrap();
        assert_eq!(asked["files"]["0"]["size"], 11);
        assert_eq!(asked["info"]["deviceType"], "desktop");
        assert!(
            received[1]
                .0
                .contains("/upload?sessionId=a%20b&fileId=0&token=t%2Fk ")
        );
        assert_eq!(received[1].1, b"hello phone");
    }

    #[test]
    fn the_phone_can_say_no_or_want_a_code() {
        let no = "HTTP/1.1 403 No\r\nContent-Length: 0\r\n\r\n";
        assert!(matches!(
            try_to_send(vec![no]).0.last(),
            Some(Progress::Failed(_))
        ));
        let code = "HTTP/1.1 401 Code\r\nContent-Length: 0\r\n\r\n";
        let told = try_to_send(vec![code]).0;
        assert_eq!(told.last(), Some(&Progress::NeedsCode(true)));
    }
}
