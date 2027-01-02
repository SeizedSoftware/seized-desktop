//! The icons that programs put in the tray, through the StatusNotifierItem
//! protocol. See <https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/>.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    thread,
    time::Duration,
};

use desktop_core::desk::{Icon, TrayEntry, TrayItem};
use zbus::{
    MatchRule,
    blocking::{Connection, MessageIterator, Proxy, connection::Builder, fdo::DBusProxy},
    fdo::RequestNameFlags,
    interface,
    message::{Header, Type},
    object_server::SignalEmitter,
    zvariant::{OwnedValue, Structure, Value},
};

use crate::ShellError;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
/// A program that hangs must not stop the others for long.
const PATIENCE: Duration = Duration::from_millis(1500);
/// Larger than any icon.
const LARGEST: usize = 512;

/// Follows the tray, and passes on what the user does with it.
#[derive(Clone)]
pub struct Tray {
    connection: Connection,
}

impl Tray {
    /// Keeps the list of icons itself, unless another program does already.
    pub fn follow(tell: impl Fn(Vec<TrayItem>) + Send + 'static) -> Result<Self, ShellError> {
        let connection = Builder::session()?
            .method_timeout(PATIENCE)
            .serve_at(WATCHER_PATH, Watcher::default())?
            .build()?;
        let bus = DBusProxy::new(&connection)?;
        for interface in [WATCHER, ITEM] {
            let rule = MatchRule::builder()
                .msg_type(Type::Signal)
                .interface(interface)?;
            bus.add_match_rule(rule.build())?;
        }
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?;
        bus.add_match_rule(rule.build())?;
        let signals = MessageIterator::from(&connection);
        // Waits in line when another program has it, and takes over from it.
        connection.request_name_with_flags(WATCHER, RequestNameFlags::ReplaceExisting.into())?;
        let tray = Self { connection };
        let follower = tray.clone();
        thread::spawn(move || follower.run(signals, tell));
        Ok(tray)
    }

    fn run(&self, signals: MessageIterator, tell: impl Fn(Vec<TrayItem>)) {
        let own = self.connection.unique_name().map(ToString::to_string);
        let host = format!("{WATCHER}.Host-{}", std::process::id());
        let register = || {
            // Some programs only show an icon when somebody says it will be seen.
            if let Ok(watcher) = self.proxy(WATCHER, WATCHER_PATH, WATCHER) {
                let _ = watcher.call_method("RegisterStatusNotifierHost", &(host.as_str(),));
            }
        };
        register();
        let mut told = Vec::new();
        let update = |told: &mut Vec<TrayItem>| {
            let items = self.items();
            if items != *told {
                told.clone_from(&items);
                tell(items);
            }
        };
        update(&mut told);
        for message in signals.flatten() {
            let header = message.header();
            if header.message_type() != Type::Signal {
                continue;
            }
            if header
                .member()
                .is_some_and(|name| name == "NameOwnerChanged")
            {
                let Ok((name, _, _)) = message.body().deserialize::<(String, String, String)>()
                else {
                    continue;
                };
                if name == WATCHER {
                    register();
                } else {
                    // A program that ends takes its icons along.
                    self.forget(&name);
                    if !told.iter().any(|item| address(&item.id).0 == name) {
                        continue;
                    }
                }
            } else if header.sender().map(ToString::to_string) == own
                && header.interface().is_none()
            {
                continue;
            }
            update(&mut told);
        }
    }

    fn forget(&self, name: &str) {
        let server = self.connection.object_server();
        let Ok(watcher) = server.interface::<_, Watcher>(WATCHER_PATH) else {
            return;
        };
        let watcher = watcher.get();
        let mut items = watcher.0.lock().unwrap_or_else(PoisonError::into_inner);
        items.retain(|item| address(item).0 != name);
    }

    fn proxy<'a>(
        &'a self,
        name: &'a str,
        path: &'a str,
        interface: &'a str,
    ) -> zbus::Result<Proxy<'a>> {
        // Nothing is kept between calls: programs forget to say what changed.
        zbus::blocking::proxy::Builder::new(&self.connection)
            .destination(name)?
            .path(path)?
            .interface(interface)?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
    }

    fn items(&self) -> Vec<TrayItem> {
        let registered: Vec<String> = self
            .proxy(WATCHER, WATCHER_PATH, WATCHER)
            .and_then(|watcher| watcher.get_property("RegisteredStatusNotifierItems"))
            .unwrap_or_default();
        let items = registered.iter().filter_map(|id| self.item(id));
        items.collect()
    }

    fn all(&self, id: &str) -> Option<HashMap<String, OwnedValue>> {
        let (name, path) = address(id);
        let proxy = self.proxy(name, path, "org.freedesktop.DBus.Properties");
        proxy.ok()?.call("GetAll", &(ITEM,)).ok()
    }

    /// `None` for one that hides itself, or has gone.
    fn item(&self, id: &str) -> Option<TrayItem> {
        let all = self.all(id)?;
        let text = |name: &str| match all.get(name).map(|value| &**value) {
            Some(Value::Str(text)) if !text.is_empty() => Some(text.to_string()),
            _ => None,
        };
        let status = text("Status").unwrap_or_default();
        if status == "Passive" {
            return None;
        }
        let needs_attention = status == "NeedsAttention";
        let icon = |name: &str, picture: &str| {
            let named = text(name).map(|name| match text("IconThemePath") {
                // Its own folder of icons, beside those of the system.
                Some(folder) if !name.starts_with('/') => ["svg", "png"]
                    .map(|ending| format!("{folder}/{name}.{ending}"))
                    .into_iter()
                    .find(|path| std::path::Path::new(path).exists())
                    .unwrap_or(name),
                _ => name,
            });
            let pixels = || best(all.get(picture)?);
            named.map(Icon::Named).or_else(pixels)
        };
        let attention = needs_attention
            .then(|| icon("AttentionIconName", "AttentionIconPixmap"))
            .flatten();
        Some(TrayItem {
            id: id.to_owned(),
            title: text("Title").or_else(|| text("Id")).unwrap_or_default(),
            icon: attention
                .or_else(|| icon("IconName", "IconPixmap"))
                .unwrap_or_default(),
            needs_attention,
            only_menu: matches!(
                all.get("ItemIsMenu").map(|one| &**one),
                Some(Value::Bool(true))
            ),
        })
    }

    /// A click on the icon. Returns whether the program did something with it;
    /// many only have a menu.
    pub fn activate(&self, id: &str) -> bool {
        self.tell_item(id, "Activate")
    }

    /// A click with the middle button.
    pub fn activate_second(&self, id: &str) -> bool {
        self.tell_item(id, "SecondaryActivate")
    }

    fn tell_item(&self, id: &str, what: &str) -> bool {
        let (name, path) = address(id);
        let proxy = self.proxy(name, path, ITEM);
        proxy.is_ok_and(|proxy| proxy.call_method(what, &(0i32, 0i32)).is_ok())
    }

    fn menu_path(&self, id: &str) -> Option<String> {
        match &**self.all(id)?.get("Menu")? {
            Value::ObjectPath(path) => Some(path.to_string()),
            Value::Str(path) => Some(path.to_string()),
            _ => None,
        }
    }

    /// The lines of its menu, the menus inside it included. Empty without one.
    pub fn menu(&self, id: &str) -> Vec<TrayEntry> {
        let read = || {
            let path = self.menu_path(id)?;
            let menu = self.proxy(address(id).0, &path, MENU).ok()?;
            // Some programs only fill their menu when they hear that it opens.
            let _ = menu.call_method("AboutToShow", &(0i32,));
            let nothing: [&str; 0] = [];
            let reply = menu
                .call_method("GetLayout", &(0i32, -1i32, &nothing[..]))
                .ok()?;
            let body = reply.body();
            let layout: Structure<'_> = body.deserialize().ok()?;
            let [Value::U32(_), Value::Structure(top)] = layout.fields() else {
                return None;
            };
            let mut entries = Vec::new();
            lines(top, 0, &mut entries);
            Some(entries)
        };
        read().unwrap_or_default()
    }

    /// A click on a line of its menu.
    pub fn choose(&self, id: &str, entry: i32) {
        let choose = || {
            let path = self.menu_path(id)?;
            let menu = self.proxy(address(id).0, &path, MENU).ok()?;
            let event = (entry, "clicked", Value::I32(0), 0u32);
            menu.call_method("Event", &event).ok()
        };
        // The program is gone when this fails, and so is its icon soon.
        let _ = choose();
    }
}

/// The name on the bus and the object, from `:1.5/StatusNotifierItem`.
fn address(id: &str) -> (&str, &str) {
    id.find('/')
        .map_or((id, ITEM_PATH), |at| (&id[..at], &id[at..]))
}

/// Goes through a menu: its id, its properties and what is inside it.
fn lines(entry: &Structure<'_>, depth: u8, to: &mut Vec<TrayEntry>) {
    /// Menus do not go this deep.
    const DEEPEST: u8 = 6;
    let [Value::I32(id), Value::Dict(about), Value::Array(inside)] = entry.fields() else {
        return;
    };
    let get = |name: &str| -> Option<Value<'_>> {
        let found = about.iter().find_map(|(key, value)| match key {
            Value::Str(key) if key.as_str() == name => Some(value),
            _ => None,
        });
        match found? {
            Value::Value(value) => value.try_clone().ok(),
            value => value.try_clone().ok(),
        }
    };
    let text = |name: &str| match get(name) {
        Some(Value::Str(text)) => text.to_string(),
        _ => String::new(),
    };
    let is_off = |name: &str| matches!(get(name), Some(Value::Bool(false)));
    if is_off("visible") || depth > DEEPEST {
        return;
    }
    // The top of a menu is not a line of it.
    if depth > 0 {
        to.push(TrayEntry {
            id: *id,
            label: match text("type").as_str() {
                "separator" => String::new(),
                _ => label(&text("label")),
            },
            is_enabled: !is_off("enabled"),
            is_checked: match (text("toggle-type").as_str(), get("toggle-state")) {
                ("checkmark" | "radio", Some(Value::I32(state))) => Some(state == 1),
                _ => None,
            },
            depth: depth - 1,
        });
    }
    for one in inside.iter() {
        let one = match one {
            Value::Value(value) => value,
            value => value,
        };
        if let Value::Structure(entry) = one {
            lines(entry, depth + 1, to);
        }
    }
}

/// Without the underscore that marks the letter to press.
fn label(text: &str) -> String {
    text.replace("__", "\u{0}")
        .replace('_', "")
        .replace('\u{0}', "_")
}

/// The largest picture of an icon: width, height, and pixels as ARGB.
fn best(pictures: &Value<'_>) -> Option<Icon> {
    let Value::Array(pictures) = pictures else {
        return None;
    };
    let read = |picture: &Value<'_>| {
        let Value::Structure(picture) = picture else {
            return None;
        };
        let [Value::I32(width), Value::I32(height), Value::Array(bytes)] = picture.fields() else {
            return None;
        };
        let bytes = Vec::<u8>::try_from(Value::Array(bytes.try_clone().ok()?)).ok()?;
        let (width, height) = (
            usize::try_from(*width).ok()?,
            usize::try_from(*height).ok()?,
        );
        pixels(width, height, |x, y| {
            let at = (y * width + x) * 4;
            let [alpha, red, green, blue] = *bytes.get(at..at + 4)?.as_array()?;
            Some([red, green, blue, alpha])
        })
    };
    let pictures = pictures.iter().filter_map(read);
    pictures.max_by_key(|picture| match picture {
        Icon::Pixels { width, .. } => *width,
        _ => 0,
    })
}

/// A picture from its pixels. `None` when it is too large or has too few.
pub(crate) fn pixels(
    width: usize,
    height: usize,
    at: impl Fn(usize, usize) -> Option<[u8; 4]>,
) -> Option<Icon> {
    if width == 0 || height == 0 || width > LARGEST || height > LARGEST {
        return None;
    }
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            rgba.extend(at(x, y)?);
        }
    }
    Some(Icon::Pixels {
        width: width as u32,
        height: height as u32,
        rgba,
    })
}

/// Keeps the list that programs add their icons to.
#[derive(Default)]
struct Watcher(Mutex<Vec<String>>);

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(
        &self,
        service: &str,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        let sender = header.sender().map(ToString::to_string).unwrap_or_default();
        // Some give a path, some a name, and some both.
        let id = if service.starts_with('/') {
            format!("{sender}{service}")
        } else if service.contains('/') {
            service.to_owned()
        } else {
            // By the sender, as that is the name that is heard to go away.
            format!("{sender}{ITEM_PATH}")
        };
        {
            let mut items = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if items.contains(&id) {
                return Ok(());
            }
            items.push(id.clone());
        }
        emitter.status_notifier_item_registered(&id).await?;
        Ok(())
    }

    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_has_a_name_and_an_object() {
        assert_eq!(address(":1.5/org/app/item"), (":1.5", "/org/app/item"));
        assert_eq!(address(":1.5"), (":1.5", ITEM_PATH));
    }

    #[test]
    fn a_label_shows_without_its_key() {
        assert_eq!(label("_Open snake__case"), "Open snake_case");
    }

    #[test]
    fn the_largest_picture_is_used_and_turned_into_rgba() {
        let picture = |size: i32, bytes: Vec<u8>| (size, size, bytes);
        let argb = vec![9, 1, 2, 3];
        let pictures = vec![
            picture(1, argb.clone()),
            picture(2, argb.repeat(4)),
            // Says it is large, and is not.
            picture(64, argb),
        ];
        let Some(Icon::Pixels { width, rgba, .. }) = best(&Value::from(pictures)) else {
            panic!("there is a picture");
        };
        assert_eq!(width, 2);
        assert_eq!(rgba[..4], [1, 2, 3, 9]);
    }
}
