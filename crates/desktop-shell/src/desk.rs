//! Follows the open windows, the workspaces and the monitors, and acts on them.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

use desktop_core::desk::{Desk, Window, WindowAction, Workspace};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop, event_created_child,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_output::{self, WlOutput},
        wl_registry::{self, WlRegistry},
        wl_seat::WlSeat,
    },
};
use wayland_protocols::ext::{
    foreign_toplevel_list::v1::client::{
        ext_foreign_toplevel_handle_v1::{self as listed, ExtForeignToplevelHandleV1 as Listed},
        ext_foreign_toplevel_list_v1::{self as list, ExtForeignToplevelListV1 as List},
    },
    workspace::v1::client::{
        ext_workspace_group_handle_v1::{self as group, ExtWorkspaceGroupHandleV1 as Group},
        ext_workspace_handle_v1::{self as space, ExtWorkspaceHandleV1 as Space},
        ext_workspace_manager_v1::{self as spaces, ExtWorkspaceManagerV1 as Spaces},
    },
};

use crate::{
    ShellError,
    protocol::{
        info::{
            zcosmic_toplevel_handle_v1::{self as handle, ZcosmicToplevelHandleV1 as Handle},
            zcosmic_toplevel_info_v1::{self as info, ZcosmicToplevelInfoV1 as Info},
        },
        manage::zcosmic_toplevel_manager_v1::{
            self as manager, ZcosmicToplevelManagerV1 as Manager,
        },
        workspace::zcosmic_workspace_handle_v1::ZcosmicWorkspaceHandleV1 as OldSpace,
    },
};

/// What changed around the windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskNews {
    Desk(Desk),
    /// The names of the connected monitors.
    Monitors(Vec<String>),
    /// The compositor went away.
    Lost,
}

/// Acts on windows and workspaces. What is gone already is ignored.
#[derive(Clone)]
pub struct DeskControl {
    connection: Connection,
    shared: Arc<Mutex<Objects>>,
}

/// What requests need, kept up to date by the thread that listens.
#[derive(Default)]
struct Objects {
    seat: Option<WlSeat>,
    manager: Option<Manager>,
    spaces: Option<Spaces>,
    windows: Vec<(u64, Handle, Vec<WlOutput>)>,
    workspaces: Vec<(u64, Space)>,
}

impl DeskControl {
    pub fn window(&self, id: u64, action: WindowAction) {
        let objects = lock(&self.shared);
        let found = objects.windows.iter().find(|(other, ..)| *other == id);
        let (Some((_, handle, outputs)), Some(manager)) = (found, &objects.manager) else {
            return;
        };
        match action {
            WindowAction::Activate => {
                if let Some(seat) = &objects.seat {
                    manager.unset_minimized(handle);
                    manager.activate(handle, seat);
                }
            }
            WindowAction::Minimize => manager.set_minimized(handle),
            WindowAction::Maximize(true) => manager.set_maximized(handle),
            WindowAction::Maximize(false) => manager.unset_maximized(handle),
            WindowAction::Close => manager.close(handle),
            WindowAction::Move(workspace) => {
                let mut spaces = objects.workspaces.iter();
                let space = spaces.find(|(other, _)| *other == workspace);
                if let (Some((_, space)), Some(output)) = (space, outputs.first())
                    && manager.version() >= manager::REQ_MOVE_TO_EXT_WORKSPACE_SINCE
                {
                    manager.move_to_ext_workspace(handle, space, output);
                }
            }
        }
        // Without a compositor there is nothing to act on.
        let _ = self.connection.flush();
    }

    pub fn open_workspace(&self, id: u64) {
        let objects = lock(&self.shared);
        let space = objects.workspaces.iter().find(|(other, _)| *other == id);
        if let (Some((_, space)), Some(spaces)) = (space, &objects.spaces) {
            space.activate();
            spaces.commit();
            let _ = self.connection.flush();
        }
    }
}

fn lock(shared: &Mutex<Objects>) -> MutexGuard<'_, Objects> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts following. `tell` gets everything once, and then what changes. A
/// desktop without the protocols for windows still tells its monitors.
pub fn follow(tell: impl Fn(DeskNews) + Send + 'static) -> Result<DeskControl, ShellError> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Follower>(&connection)?;
    let handle = queue.handle();
    let shared = Arc::new(Mutex::new(Objects {
        seat: globals.bind(&handle, 1..=9, ()).ok(),
        manager: globals.bind(&handle, 1..=4, ()).ok(),
        // Bound before the windows, which name the workspaces they are on.
        spaces: globals.bind(&handle, 1..=1, ()).ok(),
        ..Objects::default()
    }));
    let mut follower = Follower {
        tell: Box::new(tell),
        shared: Arc::clone(&shared),
        info: globals.bind(&handle, 2..=3, ()).ok(),
        outputs: Vec::new(),
        windows: Vec::new(),
        groups: Vec::new(),
        workspaces: Vec::new(),
        next_id: 1,
        told: None,
        told_monitors: Vec::new(),
    };
    for global in globals.contents().clone_list() {
        if global.interface == WlOutput::interface().name {
            follower.add_output(globals.registry(), global.name, global.version, &handle);
        }
    }
    // Last, so the rest is there when the first window comes.
    if follower.info.is_some() {
        let _: Option<List> = globals.bind(&handle, 1..=1, ()).ok();
    }
    queue.roundtrip(&mut follower)?;
    queue.roundtrip(&mut follower)?;
    follower.tell_all();
    thread::spawn(move || run(&mut queue, &mut follower));
    Ok(DeskControl { connection, shared })
}

fn run(queue: &mut EventQueue<Follower>, follower: &mut Follower) {
    while queue.blocking_dispatch(follower).is_ok() {
        follower.tell_all();
    }
    (follower.tell)(DeskNews::Lost);
}

struct Output {
    global: u32,
    output: WlOutput,
    name: Option<String>,
}

struct Open {
    id: u64,
    listed: Listed,
    handle: Option<Handle>,
    window: Window,
    outputs: Vec<WlOutput>,
    spaces: Vec<Space>,
    /// Whether its first description is complete.
    is_known: bool,
}

struct Known {
    id: u64,
    space: Space,
    workspace: Workspace,
    order: Vec<u32>,
}

struct Together {
    group: Group,
    outputs: Vec<WlOutput>,
    spaces: Vec<Space>,
}

struct Follower {
    tell: Box<dyn Fn(DeskNews) + Send>,
    shared: Arc<Mutex<Objects>>,
    info: Option<Info>,
    outputs: Vec<Output>,
    windows: Vec<Open>,
    groups: Vec<Together>,
    workspaces: Vec<Known>,
    next_id: u64,
    told: Option<Desk>,
    told_monitors: Vec<String>,
}

impl Follower {
    fn add_output(
        &mut self,
        registry: &WlRegistry,
        global: u32,
        version: u32,
        handle: &QueueHandle<Self>,
    ) {
        let output = registry.bind(global, version.min(4), handle, ());
        let name = None;
        self.outputs.push(Output {
            global,
            output,
            name,
        });
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn names(&self, outputs: &[WlOutput]) -> Vec<String> {
        let known = self.outputs.iter();
        let here = known.filter(|one| outputs.contains(&one.output));
        here.filter_map(|one| one.name.clone()).collect()
    }

    fn desk(&self) -> Desk {
        let id = |space: &Space| {
            let known = self.workspaces.iter().find(|one| one.space == *space);
            known.map(|one| one.id)
        };
        let windows = self.windows.iter().filter(|open| open.is_known);
        let windows = windows.map(|open| Window {
            id: open.id,
            monitors: self.names(&open.outputs),
            workspaces: open.spaces.iter().filter_map(id).collect(),
            ..open.window.clone()
        });
        let mut ordered: Vec<&Known> = self.workspaces.iter().collect();
        ordered.sort_by(|one, other| one.order.cmp(&other.order));
        let workspaces = ordered.into_iter().map(|one| {
            let mut groups = self.groups.iter();
            let group = groups.find(|group| group.spaces.contains(&one.space));
            Workspace {
                id: one.id,
                monitors: group.map_or_else(Vec::new, |group| self.names(&group.outputs)),
                ..one.workspace.clone()
            }
        });
        Desk {
            windows: windows.collect(),
            workspaces: workspaces.collect(),
        }
    }

    /// Tells what is different from the last time.
    fn tell_all(&mut self) {
        let monitors: Vec<_> = self
            .outputs
            .iter()
            .filter_map(|one| one.name.clone())
            .collect();
        if monitors != self.told_monitors {
            self.told_monitors.clone_from(&monitors);
            (self.tell)(DeskNews::Monitors(monitors));
        }
        let desk = self.desk();
        if self.told.as_ref() == Some(&desk) {
            return;
        }
        {
            let mut shared = lock(&self.shared);
            let windows = self.windows.iter();
            shared.windows = windows
                .filter_map(|open| Some((open.id, open.handle.clone()?, open.outputs.clone())))
                .collect();
            let workspaces = self.workspaces.iter();
            shared.workspaces = workspaces.map(|one| (one.id, one.space.clone())).collect();
        }
        self.told = Some(desk.clone());
        (self.tell)(DeskNews::Desk(desk));
    }

    fn by_listed(&mut self, listed: &Listed) -> Option<&mut Open> {
        self.windows.iter_mut().find(|open| open.listed == *listed)
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Follower {
    fn event(
        follower: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } if interface == WlOutput::interface().name => {
                follower.add_output(registry, name, version, handle);
            }
            wl_registry::Event::GlobalRemove { name } => {
                follower.outputs.retain(|one| one.global != name);
            }
            _ => {}
        }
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
        if let wl_output::Event::Name { name } = event
            && let Some(one) = follower
                .outputs
                .iter_mut()
                .find(|one| one.output == *output)
        {
            one.name = Some(name);
        }
    }
}

impl Dispatch<List, ()> for Follower {
    fn event(
        follower: &mut Self,
        _: &List,
        event: list::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let list::Event::Toplevel { toplevel } = event else {
            return;
        };
        let info = follower.info.as_ref();
        let more = info.map(|info| info.get_cosmic_toplevel(&toplevel, handle, ()));
        let id = follower.id();
        follower.windows.push(Open {
            id,
            listed: toplevel,
            handle: more,
            window: Window::default(),
            outputs: Vec::new(),
            spaces: Vec::new(),
            is_known: false,
        });
    }

    event_created_child!(Follower, List, [
        list::EVT_TOPLEVEL_OPCODE => (Listed, ()),
    ]);
}

impl Dispatch<Listed, ()> for Follower {
    fn event(
        follower: &mut Self,
        listed: &Listed,
        event: listed::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, listed::Event::Closed) {
            follower.windows.retain(|open| {
                let is_closed = open.listed == *listed;
                if let (true, Some(handle)) = (is_closed, &open.handle) {
                    handle.destroy();
                }
                !is_closed
            });
            listed.destroy();
            return;
        }
        let Some(open) = follower.by_listed(listed) else {
            return;
        };
        match event {
            listed::Event::Title { title } => open.window.title = title,
            listed::Event::AppId { app_id } => open.window.app = app_id,
            listed::Event::Done => open.is_known = true,
            _ => {}
        }
    }
}

impl Dispatch<Handle, ()> for Follower {
    fn event(
        follower: &mut Self,
        of: &Handle,
        event: handle::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let mut windows = follower.windows.iter_mut();
        let Some(open) = windows.find(|open| open.handle.as_ref() == Some(of)) else {
            return;
        };
        match event {
            handle::Event::OutputEnter { output } => open.outputs.push(output),
            handle::Event::OutputLeave { output } => open.outputs.retain(|one| *one != output),
            handle::Event::ExtWorkspaceEnter { workspace } => open.spaces.push(workspace),
            handle::Event::ExtWorkspaceLeave { workspace } => {
                open.spaces.retain(|one| *one != workspace);
            }
            handle::Event::State { state } => {
                let has = |wanted: handle::State| numbers(&state).any(|one| one == wanted as u32);
                open.window.is_active = has(handle::State::Activated);
                open.window.is_minimized = has(handle::State::Minimized);
                open.window.is_maximized = has(handle::State::Maximized);
            }
            _ => {}
        }
    }
}

/// Wayland sends lists of numbers as bytes, in the computer's own order.
fn numbers(bytes: &[u8]) -> impl Iterator<Item = u32> {
    let (numbers, _) = bytes.as_chunks();
    numbers.iter().map(|one| u32::from_ne_bytes(*one))
}

impl Dispatch<Spaces, ()> for Follower {
    fn event(
        follower: &mut Self,
        _: &Spaces,
        event: spaces::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            spaces::Event::WorkspaceGroup { workspace_group } => follower.groups.push(Together {
                group: workspace_group,
                outputs: Vec::new(),
                spaces: Vec::new(),
            }),
            spaces::Event::Workspace { workspace } => {
                let id = follower.id();
                follower.workspaces.push(Known {
                    id,
                    space: workspace,
                    workspace: Workspace::default(),
                    order: Vec::new(),
                });
            }
            _ => {}
        }
    }

    event_created_child!(Follower, Spaces, [
        spaces::EVT_WORKSPACE_GROUP_OPCODE => (Group, ()),
        spaces::EVT_WORKSPACE_OPCODE => (Space, ()),
    ]);
}

impl Dispatch<Group, ()> for Follower {
    fn event(
        follower: &mut Self,
        of: &Group,
        event: group::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, group::Event::Removed) {
            follower.groups.retain(|one| one.group != *of);
            of.destroy();
            return;
        }
        let Some(one) = follower.groups.iter_mut().find(|one| one.group == *of) else {
            return;
        };
        match event {
            group::Event::OutputEnter { output } => one.outputs.push(output),
            group::Event::OutputLeave { output } => one.outputs.retain(|other| *other != output),
            group::Event::WorkspaceEnter { workspace } => one.spaces.push(workspace),
            group::Event::WorkspaceLeave { workspace } => {
                one.spaces.retain(|other| *other != workspace);
            }
            _ => {}
        }
    }
}

impl Dispatch<Space, ()> for Follower {
    fn event(
        follower: &mut Self,
        of: &Space,
        event: space::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, space::Event::Removed) {
            follower.workspaces.retain(|one| one.space != *of);
            of.destroy();
            return;
        }
        let mut workspaces = follower.workspaces.iter_mut();
        let Some(one) = workspaces.find(|one| one.space == *of) else {
            return;
        };
        match event {
            space::Event::Name { name } => one.workspace.name = name,
            space::Event::Coordinates { coordinates } => {
                one.order = numbers(&coordinates).collect();
            }
            space::Event::State { state } => {
                let state = state.into_result().unwrap_or(space::State::empty());
                one.workspace.is_active = state.contains(space::State::Active);
                one.workspace.is_urgent = state.contains(space::State::Urgent);
            }
            _ => {}
        }
    }
}

impl Dispatch<Info, ()> for Follower {
    fn event(
        _: &mut Self,
        _: &Info,
        _: info::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    // Only the first version of the protocol sends these.
    event_created_child!(Follower, Info, [
        info::EVT_TOPLEVEL_OPCODE => (Handle, ()),
    ]);
}

delegate_noop!(Follower: ignore WlSeat);
delegate_noop!(Follower: ignore Manager);
delegate_noop!(Follower: ignore OldSpace);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_come_as_bytes() {
        let bytes: Vec<u8> = [2u32, 0].iter().flat_map(|one| one.to_ne_bytes()).collect();
        assert_eq!(numbers(&bytes).collect::<Vec<_>>(), [2, 0]);
        assert_eq!(numbers(&bytes[..3]).count(), 0);
    }
}
