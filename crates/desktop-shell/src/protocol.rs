//! COSMIC's own Wayland protocols for taskbars, generated from the files in
//! `protocols`. Those files allow any use; COSMIC's ready-made crate for them
//! is GPL-3.0-only.

// The generator writes the code, including the few unsafe lines that describe
// the messages to libwayland.
#![allow(
    unsafe_code,
    clippy::all,
    clippy::undocumented_unsafe_blocks,
    clippy::unwrap_used,
    clippy::expect_used,
    missing_docs,
    non_upper_case_globals,
    non_camel_case_types,
    unused
)]

pub mod workspace {
    use wayland_client::{self, protocol::*};

    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("./protocols/cosmic-workspace-unstable-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("./protocols/cosmic-workspace-unstable-v1.xml");
}

pub mod info {
    use super::workspace::*;
    use wayland_client::{self, protocol::*};
    use wayland_protocols::ext::{foreign_toplevel_list::v1::client::*, workspace::v1::client::*};

    pub mod __interfaces {
        use super::super::workspace::__interfaces::*;
        use wayland_client::protocol::__interfaces::*;
        use wayland_protocols::ext::{
            foreign_toplevel_list::v1::client::__interfaces::*,
            workspace::v1::client::__interfaces::*,
        };
        wayland_scanner::generate_interfaces!("./protocols/cosmic-toplevel-info-unstable-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("./protocols/cosmic-toplevel-info-unstable-v1.xml");
}

pub mod manage {
    use super::{info::*, workspace::*};
    use wayland_client::{self, protocol::*};
    use wayland_protocols::ext::workspace::v1::client::*;

    pub mod __interfaces {
        use super::super::{info::__interfaces::*, workspace::__interfaces::*};
        use wayland_client::protocol::__interfaces::*;
        use wayland_protocols::ext::workspace::v1::client::__interfaces::*;
        wayland_scanner::generate_interfaces!(
            "./protocols/cosmic-toplevel-management-unstable-v1.xml"
        );
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!(
        "./protocols/cosmic-toplevel-management-unstable-v1.xml"
    );
}
