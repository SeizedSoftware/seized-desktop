//! A small web server. Phones answer to it, and a browser can get the files from
//! it: only those, and only with the link.

use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use desktop_core::{files, send::News};

use super::{
    Parcel, Reporter, discovery,
    local_send::{About, PORT, escape},
};

/// More at the same time are refused.
const MOST_VISITORS: usize = 16;
/// A request is never longer than this.
const LONGEST: u64 = 64 * 1024;

pub struct Server {
    port: u16,
    secret: String,
}

struct Shop {
    about: About,
    parcels: Arc<Vec<Parcel>>,
    reporter: Reporter,
    secret: String,
}

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

impl Server {
    /// Puts its port in `about`.
    pub fn open(
        about: &mut About,
        parcels: Arc<Vec<Parcel>>,
        reporter: Reporter,
        secret: String,
    ) -> io::Result<Self> {
        // The usual port is taken when LocalSend is open on this computer.
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT))
            .or_else(|_| TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)))?;
        about.port = listener.local_addr()?.port();
        let server = Self {
            port: about.port,
            secret: secret.clone(),
        };
        let shop = Arc::new(Shop {
            about: about.clone(),
            parcels,
            reporter,
            secret,
        });
        let visitors = Arc::new(AtomicUsize::new(0));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if visitors.fetch_add(1, Ordering::Relaxed) >= MOST_VISITORS {
                    visitors.fetch_sub(1, Ordering::Relaxed);
                    continue;
                }
                let (shop, visitors) = (Arc::clone(&shop), Arc::clone(&visitors));
                thread::spawn(move || {
                    // A visitor who leaves is no problem.
                    let _ = shop.serve(stream);
                    visitors.fetch_sub(1, Ordering::Relaxed);
                });
            }
        });
        Ok(server)
    }

    /// `None` without a network.
    pub fn link(&self) -> Option<String> {
        // Nothing is sent. This only tells which address the computer would use.
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
        let address = SocketAddr::new(socket.local_addr().ok()?.ip(), self.port);
        Some(format!("http://{address}/{}", self.secret))
    }
}

impl Shop {
    fn serve(&self, mut stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        stream.set_write_timeout(Some(Duration::from_secs(60)))?;
        let from = stream.peer_addr()?.ip();
        let request = read(&stream)?;
        let path = request.path.split('?').next().unwrap_or_default();
        match (request.method.as_str(), path) {
            ("POST", "/api/localsend/v2/register") => self.register(&request.body, from, stream),
            ("GET", "/api/localsend/v2/info") => self.introduce(stream),
            ("GET" | "HEAD", path) => {
                let is_look = request.method == "HEAD";
                let rest = path.strip_prefix('/').unwrap_or_default();
                match rest.strip_prefix(&self.secret) {
                    Some("" | "/") => answer(
                        &mut stream,
                        "200 OK",
                        "text/html; charset=utf-8",
                        &self.page(),
                    ),
                    Some(rest) => {
                        let number = rest.strip_prefix('/').and_then(|one| one.parse().ok());
                        match number.and_then(|number: usize| self.parcels.get(number)) {
                            Some(parcel) => self.hand_over(parcel, is_look, stream),
                            None => missing(&mut stream),
                        }
                    }
                    None => missing(&mut stream),
                }
            }
            // Also when a phone wants to send something.
            _ => answer(&mut stream, "403 Forbidden", "text/plain", ""),
        }
    }

    fn register(&self, body: &[u8], from: IpAddr, stream: TcpStream) -> io::Result<()> {
        let about: About = serde_json::from_slice(body)?;
        if let Some(device) = discovery::device(&about, from, &self.about) {
            self.reporter.tell(News::Found(device));
        }
        self.introduce(stream)
    }

    fn introduce(&self, mut stream: TcpStream) -> io::Result<()> {
        let about = serde_json::to_string(&self.about)?;
        answer(&mut stream, "200 OK", "application/json", &about)
    }

    fn hand_over(&self, parcel: &Parcel, is_look: bool, mut stream: TcpStream) -> io::Result<()> {
        let Ok(file) = File::open(&parcel.path) else {
            return missing(&mut stream);
        };
        let size = file.metadata()?.len();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\n\
             Content-Length: {size}\r\nContent-Disposition: attachment; filename*=UTF-8''{}\r\n\
             X-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            escape(&parcel.name)
        )?;
        if !is_look && io::copy(&mut file.take(size), &mut stream)? == size {
            self.reporter.tell(News::Fetched(parcel.name.clone()));
        }
        Ok(())
    }

    fn page(&self) -> String {
        let rows: String = self
            .parcels
            .iter()
            .enumerate()
            .map(|(number, parcel)| {
                format!(
                    "<a href=\"/{}/{number}\"><b>{}</b><span>{}</span></a>",
                    self.secret,
                    plain(&parcel.name),
                    files::size(parcel.size)
                )
            })
            .collect();
        format!(
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width\"><title>Seized Desktop</title>\
             <style>{STYLE}</style><h1>SEIZED DESKTOP</h1><p>From {}. Tap a file to save it.</p>{rows}",
            plain(&self.about.alias)
        )
    }
}

const STYLE: &str = "body{background:#13120e;color:#ebe5d8;font:17px ui-monospace,monospace;\
    margin:0 auto;padding:28px 20px;max-width:640px}h1{color:#ff5a5f;font-size:18px}\
    p{color:#a09a8a}a{display:flex;justify-content:space-between;gap:16px;padding:18px 16px;\
    margin:10px 0;color:inherit;text-decoration:none;border:1px solid #45423a}\
    a:active{border-color:#ff5a5f}b{overflow-wrap:anywhere}span{color:#a09a8a;white-space:nowrap}";

fn read(stream: &TcpStream) -> io::Result<Request> {
    let mut reader = BufReader::new(stream.take(LONGEST));
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut words = first.split_whitespace().map(str::to_owned);
    let (method, path) = words
        .next()
        .zip(words.next())
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let Some((name, value)) = line.split_once(':') else {
            break;
        };
        if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = Vec::new();
    reader.take(length).read_to_end(&mut body)?;
    Ok(Request { method, path, body })
}

fn answer(stream: &mut TcpStream, status: &str, kind: &str, body: &str) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn missing(stream: &mut TcpStream) -> io::Result<()> {
    answer(
        stream,
        "404 Not Found",
        "text/plain",
        "There is nothing here.",
    )
}

/// Without any meaning in HTML.
fn plain(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn ask(port: u16, request: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    #[test]
    fn only_the_files_are_given_and_only_with_the_link() {
        let path =
            std::env::temp_dir().join(format!("seized-desktop <web> {}", std::process::id()));
        std::fs::write(&path, "for you").unwrap();
        let parcels = Arc::new(vec![Parcel::new(path.clone()).unwrap()]);
        let (tell, told) = mpsc::channel();
        let reporter = Reporter::default();
        *reporter.0.lock().unwrap() = Some(Box::new(move |news| tell.send(news).unwrap()));
        let mut about = About::me("me".into());
        Server::open(&mut about, parcels, reporter, "secret".into()).unwrap();
        let get = |path: &str| ask(about.port, &format!("GET {path} HTTP/1.1\r\n\r\n"));

        assert!(get("/secret").contains("seized-desktop &lt;web&gt;"));
        let file = get("/secret/0");
        assert!(file.ends_with("\r\n\r\nfor you") && file.contains("seized-desktop%20%3Cweb%3E"));
        assert!(matches!(told.recv().unwrap(), News::Fetched(_)));
        for path in [
            "/",
            "/0",
            "/other/0",
            "/secret/1",
            "/secret0",
            "/secret/../0",
        ] {
            assert!(get(path).starts_with("HTTP/1.1 404"), "{path}");
        }

        let body = r#"{"alias":"Phone","fingerprint":"x","port":1,"protocol":"https"}"#;
        let call = format!(
            "POST /api/localsend/v2/register HTTP/1.1\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        );
        assert!(ask(about.port, &call).contains(r#""alias":"#));
        assert!(matches!(told.recv().unwrap(), News::Found(_)));
        std::fs::remove_file(path).unwrap();
    }
}
