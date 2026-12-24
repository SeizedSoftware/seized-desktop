//! Just enough D-Bus to ask the desktop to keep the screen on.
//!
//! Such a request lasts as long as the connection that made it, so a command
//! like `busctl`, which ends at once, cannot do this.

use std::{
    io::{self, BufRead, BufReader, Error, Read, Write},
    os::unix::{
        ffi::OsStringExt,
        net::{SocketAddr, UnixStream},
    },
    time::Duration,
};

const CALL: u8 = 1;
const REPLY: u8 = 2;
const FAILED: u8 = 3;

/// The screen stays on while this is alive.
pub struct ScreenOn {
    _connection: BufReader<UnixStream>,
}

pub fn keep_screen_on(reason: &str) -> io::Result<ScreenOn> {
    let mut connection = connect()?;
    let bus = "org.freedesktop.DBus";
    call(
        &mut connection,
        1,
        (bus, "/org/freedesktop/DBus", bus, "Hello"),
        &[],
    )?;
    let screen = "org.freedesktop.ScreenSaver";
    let place = (screen, "/org/freedesktop/ScreenSaver", screen, "Inhibit");
    call(&mut connection, 2, place, &["Seized Desktop", reason])?;
    Ok(ScreenOn {
        _connection: connection,
    })
}

fn connect() -> io::Result<BufReader<UnixStream>> {
    let address = std::env::var_os("DBUS_SESSION_BUS_ADDRESS")
        .map(OsStringExt::into_vec)
        .and_then(|address| String::from_utf8(address).ok())
        .unwrap_or_default();
    let mut result = Err(Error::other("there is no session bus"));
    for one in address.split(';') {
        let Some(rest) = one.strip_prefix("unix:") else {
            continue;
        };
        result = rest
            .split(',')
            .find_map(|pair| match pair.split_once('=') {
                Some(("path", path)) => Some(UnixStream::connect(path)),
                Some(("abstract", name)) => {
                    use std::os::linux::net::SocketAddrExt;
                    let address = SocketAddr::from_abstract_name(name);
                    Some(address.and_then(|address| UnixStream::connect_addr(&address)))
                }
                _ => None,
            })
            .unwrap_or_else(|| Err(Error::other("the address of the session bus is strange")));
        if result.is_ok() {
            break;
        }
    }
    let mut stream = result?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    // The bus checks this against who is on the other side of the socket.
    let user = rustix::process::getuid().as_raw().to_string();
    let user: String = user.bytes().map(|digit| format!("{digit:02x}")).collect();
    stream.write_all(format!("\0AUTH EXTERNAL {user}\r\n").as_bytes())?;
    let mut reader = BufReader::new(stream);
    let mut answer = String::new();
    reader.read_line(&mut answer)?;
    if !answer.starts_with("OK") {
        return Err(Error::other("the session bus refused"));
    }
    reader.get_mut().write_all(b"BEGIN\r\n")?;
    Ok(reader)
}

/// Sends a call with texts as arguments, and waits for its answer.
fn call(
    connection: &mut BufReader<UnixStream>,
    serial: u32,
    place: (&str, &str, &str, &str),
    arguments: &[&str],
) -> io::Result<()> {
    connection
        .get_mut()
        .write_all(&message(serial, place, arguments))?;
    loop {
        let (kind, answers, name) = read(connection)?;
        match kind {
            REPLY if answers == Some(serial) => return Ok(()),
            FAILED if answers == Some(serial) => {
                return Err(Error::other(
                    name.unwrap_or_else(|| "it was refused".to_owned()),
                ));
            }
            // Signals, which arrive at any moment.
            _ => {}
        }
    }
}

fn message(
    serial: u32,
    (to, path, interface, member): (&str, &str, &str, &str),
    arguments: &[&str],
) -> Vec<u8> {
    let mut body = Vec::new();
    for argument in arguments {
        text(&mut body, argument);
    }
    let mut fields = Vec::new();
    for (code, kind, value) in [
        (1, b'o', path),
        (2, b's', interface),
        (3, b's', member),
        (6, b's', to),
    ] {
        pad(&mut fields, 8);
        fields.extend([code, 1, kind, 0]);
        text(&mut fields, value);
    }
    if !arguments.is_empty() {
        pad(&mut fields, 8);
        fields.extend([8, 1, b'g', 0, arguments.len() as u8]);
        fields.extend(arguments.iter().map(|_| b's'));
        fields.push(0);
    }
    let mut message = vec![b'l', CALL, 0, 1];
    for number in [body.len() as u32, serial, fields.len() as u32] {
        message.extend(number.to_le_bytes());
    }
    message.extend(fields);
    pad(&mut message, 8);
    message.extend(body);
    message
}

fn text(to: &mut Vec<u8>, value: &str) {
    pad(to, 4);
    to.extend((value.len() as u32).to_le_bytes());
    to.extend(value.as_bytes());
    to.push(0);
}

fn pad(to: &mut Vec<u8>, boundary: usize) {
    to.resize(to.len().next_multiple_of(boundary), 0);
}

/// The kind of a message, which call it answers, and the name of an error.
fn read(from: &mut impl Read) -> io::Result<(u8, Option<u32>, Option<String>)> {
    /// Nothing that is expected here is nearly as long.
    const MOST: usize = 1 << 20;
    let mut start = [0; 16];
    from.read_exact(&mut start)?;
    let little = start[0] == b'l';
    let number = |bytes: &[u8], at: usize| -> Option<u32> {
        let bytes = bytes.get(at..at + 4)?.try_into().ok()?;
        Some(if little {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        })
    };
    let length = |at| number(&start, at).unwrap_or_default() as usize;
    let (body, fields) = (length(4), length(12));
    if body > MOST || fields > MOST {
        return Err(Error::other("the session bus sent something strange"));
    }
    let mut rest = vec![0; fields.next_multiple_of(8) + body];
    from.read_exact(&mut rest)?;
    let (mut answers, mut name) = (None, None);
    let mut at = 0;
    // Each field is a code, a signature of one letter, and the value.
    while at + 4 < fields {
        let (code, kind) = (rest[at], rest[at + 2]);
        at += 4;
        match kind {
            b'u' => {
                if code == 5 {
                    answers = number(&rest, at);
                }
                at += 4;
            }
            b'g' => at += usize::from(rest[at]) + 2,
            _ => {
                let length = number(&rest, at).unwrap_or_default() as usize;
                if code == 4 {
                    let bytes = rest.get(at + 4..at + 4 + length).unwrap_or_default();
                    name = Some(String::from_utf8_lossy(bytes).into_owned());
                }
                at += length + 5;
            }
        }
        at = at.next_multiple_of(8);
    }
    Ok((start[1], answers, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_laid_out_as_the_bus_wants() {
        let message = message(7, ("a.b", "/a", "a.b", "Go"), &["hi"]);
        assert_eq!(message[..4], [b'l', CALL, 0, 1]);
        // The length of the text, the text and its end.
        assert_eq!(message[4], 7);
        assert_eq!(message[message.len() - 7..], *b"\x02\0\0\0hi\0");
        assert_eq!((message.len() - 7) % 8, 0);
        // It can be read back.
        assert_eq!(read(&mut &message[..]).unwrap(), (CALL, None, None));
    }

    #[test]
    fn an_error_is_understood() {
        let mut fields = Vec::new();
        fields.extend([4, 1, b's', 0]);
        text(&mut fields, "org.Failed");
        pad(&mut fields, 8);
        fields.extend([5, 1, b'u', 0, 9, 0, 0, 0]);
        let mut bytes = vec![b'l', FAILED, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0];
        bytes.extend((fields.len() as u32).to_le_bytes());
        bytes.extend(fields);
        pad(&mut bytes, 8);
        let expected = (FAILED, Some(9), Some("org.Failed".to_owned()));
        assert_eq!(read(&mut &bytes[..]).unwrap(), expected);
        assert!(read(&mut &bytes[..20]).is_err());
    }
}
