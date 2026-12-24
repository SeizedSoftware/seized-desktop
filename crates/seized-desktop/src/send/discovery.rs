//! Finds devices with LocalSend open. Everyone calls out on the network, and the
//! others answer.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

use desktop_core::send::{Device, News};
use rustix::net::{AddressFamily, SocketType, bind, socket, sockopt};

use super::{
    Reporter,
    local_send::{About, PORT},
};

/// The same for every device.
const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);

/// Between two calls. A phone may open the app later.
const PACE: Duration = Duration::from_secs(3);

pub fn run(me: &About, reporter: &Reporter) -> io::Result<()> {
    let socket = open()?;
    let call = About {
        announce: Some(true),
        ..me.clone()
    };
    let call = serde_json::to_vec(&call)?;
    let mut last: Option<Instant> = None;
    let mut buffer = [0; 4096];
    loop {
        if last.is_none_or(|last| last.elapsed() > PACE) {
            // The network may be gone for a moment.
            let _ = socket.send_to(&call, (GROUP, PORT));
            last = Some(Instant::now());
        }
        if let Ok((length, from)) = socket.recv_from(&mut buffer)
            && let Ok(about) = serde_json::from_slice::<About>(&buffer[..length])
            && let Some(device) = device(&about, from.ip(), me)
        {
            reporter.tell(News::Found(device));
        }
    }
}

fn open() -> io::Result<UdpSocket> {
    let socket = socket(AddressFamily::INET, SocketType::DGRAM, None)?;
    // LocalSend itself may be open on this computer.
    sockopt::set_socket_reuseaddr(&socket, true)?;
    sockopt::set_socket_reuseport(&socket, true)?;
    bind(&socket, &SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT)))?;
    let socket = UdpSocket::from(socket);
    socket.join_multicast_v4(&GROUP, &Ipv4Addr::UNSPECIFIED)?;
    socket.set_read_timeout(Some(Duration::from_millis(500)))?;
    Ok(socket)
}

/// `None` for this program itself, and for what makes no sense.
pub fn device(about: &About, address: IpAddr, me: &About) -> Option<Device> {
    let is_known = ["http", "https"].contains(&about.protocol.as_str());
    if about.fingerprint == me.fingerprint || !is_known || about.port == 0 {
        return None;
    }
    let address = SocketAddr::new(address.to_canonical(), about.port);
    let kind = about.device_model.as_ref().or(about.device_type.as_ref());
    Some(Device {
        id: format!("{}://{address}", about.protocol),
        name: clean(&about.alias),
        kind: clean(kind.map_or("", |kind| kind)),
    })
}

/// Anyone on the network can send any name.
fn clean(text: &str) -> String {
    let visible = text.chars().filter(|character| !character.is_control());
    visible.take(40).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_is_understood_and_this_computer_is_not_listed() {
        let me = About::me("me".into());
        let call = r#"{"alias":"Nice\u0007 Phone","version":"2.0","deviceModel":"iPhone",
            "deviceType":"mobile","fingerprint":"x","port":5000,"protocol":"https",
            "download":false,"announce":true}"#;
        let mut about: About = serde_json::from_str(call).unwrap();
        let from = IpAddr::from([192, 168, 1, 7]);
        let expected = Device {
            id: "https://192.168.1.7:5000".into(),
            name: "Nice Phone".into(),
            kind: "iPhone".into(),
        };
        assert_eq!(device(&about, from, &me), Some(expected));
        about.protocol = "file".into();
        assert_eq!(device(&about, from, &me), None);
        assert_eq!(device(&me, from, &me), None);
    }
}
