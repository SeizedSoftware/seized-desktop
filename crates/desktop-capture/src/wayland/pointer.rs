//! Follows the pointer without taking it: the compositor tells screen
//! recorders where the cursor is, through cursor capture sessions, while every
//! click still reaches the window under it.

use std::{collections::HashMap, sync::mpsc, thread};

use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_output::{self, WlOutput},
        wl_pointer::WlPointer,
        wl_registry::WlRegistry,
        wl_seat::WlSeat,
    },
};
use wayland_protocols::ext::{
    image_capture_source::v1::client::{
        ext_image_capture_source_v1::ExtImageCaptureSourceV1,
        ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1 as Sources,
    },
    image_copy_capture::v1::client::{
        ext_image_copy_capture_cursor_session_v1::{Event, ExtImageCopyCaptureCursorSessionV1},
        ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1 as Manager,
    },
};

use crate::{CaptureError, Pointer};

/// Starts following the pointer on the monitors with these names. The
/// receiver ends when the connection to the compositor does.
pub fn follow(monitors: &[String]) -> Result<mpsc::Receiver<Pointer>, CaptureError> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Follower>(&connection)?;
    let handle = queue.handle();
    let unsupported = |protocol| move |source| CaptureError::Unsupported { protocol, source };
    let seat: WlSeat = globals
        .bind(&handle, 1..=9, ())
        .map_err(unsupported("wl_seat"))?;
    let sources: Sources = globals
        .bind(&handle, 1..=1, ())
        .map_err(unsupported("ext-output-image-capture-source-v1"))?;
    let manager: Manager = globals
        .bind(&handle, 1..=1, ())
        .map_err(unsupported("ext-image-copy-capture-v1"))?;
    let outputs: Vec<WlOutput> = globals
        .contents()
        .clone_list()
        .into_iter()
        .filter(|global| global.interface == WlOutput::interface().name)
        .map(|global| {
            globals
                .registry()
                .bind(global.name, global.version.min(4), &handle, ())
        })
        .collect();
    let (sender, receiver) = mpsc::channel();
    let mut follower = Follower {
        names: HashMap::new(),
        sender,
        heard: true,
        sessions: Vec::new(),
    };
    // Each output says its name in an event.
    queue.roundtrip(&mut follower)?;
    let pointer = seat.get_pointer(&handle, ());
    let mut found = false;
    for output in &outputs {
        let Some(name) = follower.names.get(&output.id().protocol_id()).cloned() else {
            continue;
        };
        if !monitors.contains(&name) {
            continue;
        }
        found = true;
        let source = sources.create_source(output, &handle, ());
        let session = manager.create_pointer_cursor_session(&source, &pointer, &handle, name);
        follower.sessions.push(session);
    }
    if !found {
        return Err(CaptureError::NoMonitors);
    }
    connection
        .flush()
        .map_err(|error| CaptureError::Dispatch(error.into()))?;
    thread::spawn(move || run(&mut queue, &mut follower));
    Ok(receiver)
}

fn run(queue: &mut EventQueue<Follower>, follower: &mut Follower) {
    // Ends when the compositor goes, or when nobody listens any more.
    while follower.heard && queue.blocking_dispatch(follower).is_ok() {}
}

struct Follower {
    /// By the output's protocol id.
    names: HashMap<u32, String>,
    sender: mpsc::Sender<Pointer>,
    heard: bool,
    sessions: Vec<ExtImageCopyCaptureCursorSessionV1>,
}

impl Dispatch<WlRegistry, GlobalListContents> for Follower {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlOutput, ()> for Follower {
    fn event(
        follower: &mut Self,
        output: &WlOutput,
        event: wl_output::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event {
            follower.names.insert(output.id().protocol_id(), name);
        }
    }
}

impl Dispatch<ExtImageCopyCaptureCursorSessionV1, String> for Follower {
    fn event(
        follower: &mut Self,
        _: &ExtImageCopyCaptureCursorSessionV1,
        event: Event,
        monitor: &String,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let pointer = match event {
            Event::Position { x, y } => Pointer::At {
                monitor: monitor.clone(),
                x,
                y,
            },
            Event::Leave => Pointer::Left {
                monitor: monitor.clone(),
            },
            _ => return,
        };
        follower.heard = follower.sender.send(pointer).is_ok();
    }
}

delegate_noop!(Follower: ignore WlSeat);
delegate_noop!(Follower: ignore WlPointer);
delegate_noop!(Follower: ExtImageCaptureSourceV1);
delegate_noop!(Follower: Sources);
delegate_noop!(Follower: Manager);
