//! Calls to the services of the system.

use std::{sync::OnceLock, time::Duration};

use zbus::blocking::{Connection, Proxy, connection::Builder, proxy};

/// Long enough to ask for a password first.
const PATIENCE: Duration = Duration::from_secs(25);

/// `None` without a system bus, as in a container.
pub fn system() -> Option<&'static Connection> {
    static BUS: OnceLock<Option<Connection>> = OnceLock::new();
    BUS.get_or_init(|| {
        let builder = Builder::system().ok()?.method_timeout(PATIENCE);
        builder.build().ok()
    })
    .as_ref()
}

/// An object whose properties are read each time.
pub fn proxy<'a>(
    bus: &Connection,
    name: &'a str,
    path: &'a str,
    interface: &'a str,
) -> Option<Proxy<'a>> {
    proxy::Builder::new(bus)
        .destination(name)
        .ok()?
        .path(path)
        .ok()?
        .interface(interface)
        .ok()?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .ok()
}
