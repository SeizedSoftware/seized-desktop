//! Receives what programs want to say, as the desktop's notification service.
//! See <https://specifications.freedesktop.org/notification-spec/latest/>.

use std::{
    collections::HashMap,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, SystemTime},
};

use desktop_core::desk::{Gone, Icon, Notice, Urgency};
use zbus::{
    blocking::{Connection, connection::Builder},
    fdo::{RequestNameFlags, RequestNameReply},
    interface,
    zvariant::Value,
};

use crate::{ShellError, tray::pixels};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// No program needs to say more, and one that does would fill the screen.
const LONGEST: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeNews {
    /// A new one, or other words for one that is there.
    Came(Box<Notice>),
    /// The program took it back.
    TakenBack(u32),
}

/// The service. It ends when this is dropped.
pub struct Notices {
    connection: Connection,
    /// Whether notices come here, rather than to another program that was first.
    pub is_ours: bool,
}

impl Notices {
    /// Takes the service over when its owner allows that, and waits in line
    /// for it otherwise.
    pub fn serve(tell: impl Fn(NoticeNews) + Send + Sync + 'static) -> Result<Self, ShellError> {
        let server = Server {
            tell: Box::new(tell),
            last: AtomicU32::new(0),
        };
        let connection = Builder::session()?.serve_at(PATH, server)?.build()?;
        let flags = RequestNameFlags::ReplaceExisting | RequestNameFlags::AllowReplacement;
        let reply = connection.request_name_with_flags(NAME, flags)?;
        Ok(Self {
            connection,
            is_ours: reply == RequestNameReply::PrimaryOwner,
        })
    }

    /// Tells the program what the user chose.
    pub fn answer(&self, id: u32, action: &str) {
        self.emit("ActionInvoked", &(id, action));
    }

    pub fn gone(&self, id: u32, why: Gone) {
        let reason: u32 = match why {
            Gone::Expired => 1,
            Gone::Dismissed => 2,
            Gone::TakenBack => 3,
        };
        self.emit("NotificationClosed", &(id, reason));
    }

    fn emit(&self, signal: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) {
        // Nobody listens any more when this fails.
        let _ = self
            .connection
            .emit_signal(None::<&str>, PATH, NAME, signal, body);
    }
}

struct Server {
    tell: Box<dyn Fn(NoticeNews) + Send + Sync>,
    last: AtomicU32,
}

#[interface(name = "org.freedesktop.Notifications")]
impl Server {
    #[zbus(out_args("capabilities"))]
    fn get_capabilities(&self) -> Vec<&str> {
        vec!["actions", "body", "icon-static", "persistence"]
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        hints: HashMap<String, Value<'_>>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id > 0 {
            replaces_id
        } else {
            // Zero is not a notice.
            self.last
                .fetch_add(1, Ordering::Relaxed)
                .wrapping_add(1)
                .max(1)
        };
        let text = |name: &str| match hints.get(name) {
            Some(Value::Str(text)) => Some(text.to_string()),
            _ => None,
        };
        let is_true = |name: &str| matches!(hints.get(name), Some(Value::Bool(true)));
        let urgency = match hints.get("urgency") {
            Some(Value::U8(0)) => Urgency::Low,
            Some(Value::U8(2)) => Urgency::Critical,
            _ => Urgency::Normal,
        };
        (self.tell)(NoticeNews::Came(Box::new(Notice {
            id,
            app: app_name.to_owned(),
            entry: text("desktop-entry"),
            icon: picture(&hints, app_icon),
            title: plain(summary),
            body: plain(body),
            urgency,
            actions: actions
                .as_chunks()
                .0
                .iter()
                .map(|[key, words]| (key.clone(), words.clone()))
                .collect(),
            time: match expire_timeout {
                0 => Some(Duration::MAX),
                time if time > 0 => Some(Duration::from_millis(time.unsigned_abs().into())),
                _ => None,
            },
            is_transient: is_true("transient"),
            came: SystemTime::now(),
        })));
        id
    }

    fn close_notification(&self, id: u32) {
        (self.tell)(NoticeNews::TakenBack(id));
    }

    #[zbus(out_args("name", "vendor", "version", "spec_version"))]
    fn get_server_information(&self) -> (&str, &str, &str, &str) {
        let version = env!("CARGO_PKG_VERSION");
        ("Seized Desktop", "Seized Software", version, "1.2")
    }
}

/// In the order the specification asks for.
fn picture(hints: &HashMap<String, Value<'_>>, icon: &str) -> Icon {
    for name in ["image-data", "image_data"] {
        if let Some(Value::Structure(picture)) = hints.get(name)
            && let Some(icon) = raw(picture.fields())
        {
            return icon;
        }
    }
    for name in ["image-path", "image_path"] {
        if let Some(Value::Str(path)) = hints.get(name)
            && !path.is_empty()
        {
            return named(path);
        }
    }
    if !icon.is_empty() {
        return named(icon);
    }
    match hints.get("icon_data") {
        Some(Value::Structure(picture)) => raw(picture.fields()).unwrap_or_default(),
        _ => Icon::None,
    }
}

fn named(path: &str) -> Icon {
    Icon::Named(path.trim_start_matches("file://").to_owned())
}

/// Width, height, bytes in a row, whether it has alpha, bits, channels, and
/// the pixels.
fn raw(fields: &[Value<'_>]) -> Option<Icon> {
    let [
        Value::I32(width),
        Value::I32(height),
        Value::I32(stride),
        Value::Bool(_),
        Value::I32(8),
        Value::I32(channels),
        Value::Array(bytes),
    ] = fields
    else {
        return None;
    };
    let bytes = Vec::<u8>::try_from(Value::Array(bytes.try_clone().ok()?)).ok()?;
    let size = |number: &i32| usize::try_from(*number).ok().filter(|size| *size > 0);
    let (width, height, stride, channels) =
        (size(width)?, size(height)?, size(stride)?, size(channels)?);
    if !(3..=4).contains(&channels) || stride < width.checked_mul(channels)? {
        return None;
    }
    pixels(width, height, |x, y| {
        let at = y.checked_mul(stride)? + x * channels;
        let pixel = bytes.get(at..at + channels)?;
        Some([
            pixel[0],
            pixel[1],
            pixel[2],
            pixel.get(3).copied().unwrap_or(255),
        ])
    })
}

/// Without the markup that the specification allows.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['<', '&']) {
        plain.push_str(&rest[..at]);
        rest = &rest[at..];
        let is_tag = rest[1..].starts_with(|next: char| next.is_ascii_alphabetic() || next == '/');
        if rest.starts_with('<')
            && is_tag
            && let Some(end) = rest.find('>')
        {
            rest = &rest[end + 1..];
            continue;
        }
        let known = [
            ("&lt;", '<'),
            ("&gt;", '>'),
            ("&amp;", '&'),
            ("&quot;", '"'),
            ("&apos;", '\''),
            ("&#39;", '\''),
        ];
        let found = known.iter().find(|(name, _)| rest.starts_with(name));
        let (length, letter) = found.map_or_else(
            || (1, if rest.starts_with('<') { '<' } else { '&' }),
            |(name, letter)| (name.len(), *letter),
        );
        plain.push(letter);
        rest = &rest[length..];
    }
    plain.push_str(rest);
    plain.trim().chars().take(LONGEST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_becomes_plain_text() {
        for (given, expected) in [
            ("<b>Hi</b> <a href=\"x\">there</a>", "Hi there"),
            ("1 &lt; 2 &amp;&amp; 3 < 4", "1 < 2 && 3 < 4"),
            ("half <b", "half <b"),
            ("fish & chips &unknown;", "fish & chips &unknown;"),
            ("é<i>é</i>", "éé"),
        ] {
            assert_eq!(plain(given), expected);
        }
    }

    #[test]
    fn a_picture_that_lies_about_its_size_is_left_out() {
        let fields = |width: i32, stride: i32, bytes: Vec<u8>| {
            vec![
                Value::I32(width),
                Value::I32(1),
                Value::I32(stride),
                Value::Bool(false),
                Value::I32(8),
                Value::I32(3),
                Value::from(bytes),
            ]
        };
        let good = raw(&fields(1, 3, vec![1, 2, 3]));
        assert!(matches!(good, Some(Icon::Pixels { rgba, .. }) if rgba == [1, 2, 3, 255]));
        assert_eq!(raw(&fields(9000, 27000, vec![1, 2, 3])), None);
        assert_eq!(raw(&fields(-1, 3, vec![1, 2, 3])), None);
        assert_eq!(raw(&fields(2, 3, vec![0; 99])), None);
    }
}
