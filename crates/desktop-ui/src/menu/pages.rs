//! Where everything stands on the home: on pages of eight by four places, side
//! by side, that are filled without holes.

use desktop_core::{Tool, ToolId, search::Entry, tools};

/// The places on a page, across and down.
pub const ACROSS: i32 = 8;
pub const DOWN: i32 = 4;
/// From one page to the next, with room between them.
const APART: i32 = ACROSS + 1;

/// Places that one tile takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

const fn cell(x: i32, y: i32, width: i32, height: i32) -> Cell {
    Cell {
        x,
        y,
        width,
        height,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub page: usize,
    pub cell: Cell,
}

/// What a place on the first page is for. What is not there leaves its place
/// to a tool.
enum For {
    Tool,
    Window,
    Program,
}

const FIRST: [(For, Cell); 13] = [
    (For::Tool, cell(0, 0, 4, 3)),
    (For::Window, cell(4, 0, 2, 2)),
    (For::Window, cell(6, 0, 2, 1)),
    (For::Window, cell(6, 1, 2, 1)),
    (For::Tool, cell(4, 2, 2, 1)),
    (For::Tool, cell(6, 2, 1, 1)),
    (For::Tool, cell(7, 2, 1, 1)),
    (For::Program, cell(0, 3, 1, 1)),
    (For::Program, cell(1, 3, 1, 1)),
    (For::Program, cell(2, 3, 1, 1)),
    (For::Program, cell(3, 3, 1, 1)),
    (For::Tool, cell(4, 3, 2, 1)),
    (For::Tool, cell(6, 3, 2, 1)),
];

/// The tools on the first page, until the user pins others.
const USUAL: [ToolId; 13] = [
    ToolId::CaptureRegion,
    ToolId::Catalogue,
    ToolId::Laser,
    ToolId::Timer,
    ToolId::QuickNotes,
    ToolId::SystemMonitor,
    ToolId::RecordRegion,
    ToolId::ClipboardHistory,
    ToolId::PickColor,
    ToolId::CopyText,
    ToolId::SendFiles,
    ToolId::Desktop,
    ToolId::Settings,
];

/// The first page: pinned tools go first, then those most people use.
pub fn first(
    pinned: &[&'static Tool],
    is_hidden: impl Fn(&Tool) -> bool,
    windows: impl IntoIterator<Item = Entry>,
    programs: impl IntoIterator<Item = Entry>,
) -> Vec<(Entry, Spot)> {
    let usual = USUAL
        .iter()
        .filter_map(|id| tools::ALL.iter().find(|tool| tool.id == *id));
    let mut shown = Vec::new();
    for tool in pinned.iter().copied().chain(usual).chain(tools::ALL) {
        if !shown.contains(&tool.id) && (pinned.contains(&tool) || !is_hidden(tool)) {
            shown.push(tool.id);
        }
    }
    let mut tools = shown.into_iter().filter_map(|id| {
        let tool = tools::ALL.iter().find(|tool| tool.id == id)?;
        Some(Entry::Tool(tool))
    });
    let (mut windows, mut programs) = (windows.into_iter(), programs.into_iter());
    let mut filled = Vec::new();
    for (wanted, cell) in FIRST {
        let found = match wanted {
            For::Tool => None,
            For::Window => windows.next(),
            For::Program => programs.next(),
        };
        if let Some(entry) = found.or_else(|| tools.next()) {
            filled.push((entry, Spot { page: 0, cell }));
        }
    }
    filled
}

/// The pages of a section, the first tile the largest.
pub fn section(count: usize) -> Vec<Spot> {
    let cells: &[Cell] = match count {
        0 => &[],
        1 => &[cell(0, 0, 8, 4)],
        2 => &[cell(0, 0, 5, 4), cell(5, 0, 3, 4)],
        3 => &[cell(0, 0, 4, 4), cell(4, 0, 4, 2), cell(4, 2, 4, 2)],
        4 => &[
            cell(0, 0, 4, 4),
            cell(4, 0, 4, 2),
            cell(4, 2, 2, 2),
            cell(6, 2, 2, 2),
        ],
        5 => &[
            cell(0, 0, 4, 2),
            cell(0, 2, 2, 2),
            cell(2, 2, 2, 2),
            cell(4, 0, 2, 4),
            cell(6, 0, 2, 4),
        ],
        6 => &[
            cell(0, 0, 4, 4),
            cell(4, 0, 2, 2),
            cell(6, 0, 2, 2),
            cell(4, 2, 2, 2),
            cell(6, 2, 2, 1),
            cell(6, 3, 2, 1),
        ],
        7 => &[
            cell(0, 0, 4, 3),
            cell(4, 0, 2, 2),
            cell(6, 0, 2, 2),
            cell(4, 2, 2, 2),
            cell(6, 2, 2, 2),
            cell(0, 3, 2, 1),
            cell(2, 3, 2, 1),
        ],
        8 => return grid(count, 2, 2, 0),
        // Many programs, each small, on as many pages as they need.
        _ => return grid(count, 1, 1, 0),
    };
    let spots = cells.iter().map(|cell| Spot {
        page: 0,
        cell: *cell,
    });
    spots.collect()
}

/// What was found: the best one large, the others in the order they match.
pub fn found(count: usize) -> Vec<Spot> {
    /// Beside the large one.
    const BESIDE: usize = 8;
    let best = (count > 0).then_some(cell(0, 0, 4, 4));
    let beside = (0..count.saturating_sub(1).min(BESIDE) as i32)
        .map(|at| cell(4 + at % 2 * 2, at / 2, 2, 1));
    let first = best.into_iter().chain(beside);
    let first = first.map(|cell| Spot { page: 0, cell });
    first
        .chain(grid(count.saturating_sub(1 + BESIDE), 2, 1, 1))
        .collect()
}

/// Tiles of one size, row by row, from page `start` on.
fn grid(count: usize, width: i32, height: i32, start: usize) -> Vec<Spot> {
    let (across, down) = (ACROSS / width, DOWN / height);
    let spots = (0..count as i32).map(|at| {
        let (page, at) = (at / (across * down), at % (across * down));
        Spot {
            page: start + page as usize,
            cell: cell(at % across * width, at / across * height, width, height),
        }
    });
    spots.collect()
}

/// The tile beside `from`, `right` and `down` from it by sign. Left and right
/// go on to the next page.
pub fn beside(spots: &[Spot], from: usize, right: i32, down: i32) -> Option<usize> {
    let start = spots.get(from)?;
    let left_of = |spot: &Spot| spot.page as i32 * APART + spot.cell.x;
    let costs = spots.iter().enumerate().filter_map(|(index, spot)| {
        if index == from || (down != 0 && spot.page != start.page) {
            return None;
        }
        let (a, b) = (start.cell, spot.cell);
        let (ax, bx) = (left_of(start), left_of(spot));
        let gap = match (right.signum(), down.signum()) {
            (1, _) => bx - ax - a.width,
            (-1, _) => ax - bx - b.width,
            (_, 1) => b.y - a.y - a.height,
            _ => a.y - b.y - b.height,
        };
        // How far it is from being level with the one it starts at.
        let (off, away) = if right != 0 {
            let over = a.y.max(b.y) - (a.y + a.height).min(b.y + b.height) + 1;
            (over, a.y.abs_diff(b.y))
        } else {
            let over = ax.max(bx) - (ax + a.width).min(bx + b.width) + 1;
            (over, ax.abs_diff(bx))
        };
        (gap >= 0).then(|| (gap * 10 + off.max(0) * 40 + away as i32 * 2, index))
    });
    costs.min().map(|(_, index)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(spots: &[Spot]) -> i32 {
        let areas = spots.iter().map(|spot| spot.cell.width * spot.cell.height);
        areas.sum()
    }

    fn overlap(a: &Spot, b: &Spot) -> bool {
        let (c, d) = (a.cell, b.cell);
        a.page == b.page
            && c.x < d.x + d.width
            && d.x < c.x + c.width
            && c.y < d.y + d.height
            && d.y < c.y + c.height
    }

    fn check(spots: &[Spot]) {
        for (at, one) in spots.iter().enumerate() {
            assert!(one.cell.x + one.cell.width <= ACROSS);
            assert!(one.cell.y + one.cell.height <= DOWN);
            assert!(!spots[..at].iter().any(|other| overlap(one, other)));
        }
    }

    #[test]
    fn sections_fill_their_page() {
        for count in 1..=8 {
            let spots = section(count);
            assert_eq!(spots.len(), count);
            assert_eq!(area(&spots), ACROSS * DOWN, "{count}");
            check(&spots);
        }
        let many = section(70);
        check(&many);
        assert_eq!(many[69].page, 2);
        for count in [0, 1, 2, 9, 10, 40] {
            let spots = found(count);
            assert_eq!(spots.len(), count);
            check(&spots);
        }
    }

    #[test]
    fn the_first_page_has_no_holes_without_windows_or_programs() {
        let filled = first(&[], |_| false, [], []);
        let spots: Vec<_> = filled.iter().map(|(_, spot)| *spot).collect();
        check(&spots);
        assert_eq!(area(&spots), ACROSS * DOWN);
        let names: std::collections::HashSet<_> = filled
            .iter()
            .filter_map(|(entry, _)| match entry {
                Entry::Tool(tool) => Some(tool.name),
                _ => None,
            })
            .collect();
        assert_eq!(names.len(), filled.len(), "each tool is there once");
    }

    #[test]
    fn a_pinned_tool_goes_first_and_a_hidden_one_goes() {
        let timer = tools::ALL.iter().find(|tool| tool.id == ToolId::Timer);
        let hidden = |tool: &Tool| tool.id == ToolId::CaptureRegion;
        let filled = first(&[timer.unwrap()], hidden, [], []);
        assert_eq!(filled[0].0, Entry::Tool(timer.unwrap()));
        let has = |id| {
            let is = |entry: &Entry| matches!(entry, Entry::Tool(tool) if tool.id == id);
            filled.iter().filter(|(entry, _)| is(entry)).count()
        };
        assert_eq!((has(ToolId::CaptureRegion), has(ToolId::Timer)), (0, 1));
    }

    #[test]
    fn the_arrow_keys_reach_every_tile() {
        let mut spots: Vec<_> = first(&[], |_| false, [], [])
            .into_iter()
            .map(|it| it.1)
            .collect();
        let mut page = 1;
        for count in [7, 4, 2, 3, 5, 4, 40] {
            let more = section(count).into_iter();
            spots.extend(more.map(|spot| Spot {
                page: page + spot.page,
                ..spot
            }));
            page = spots.last().unwrap().page + 1;
        }
        let mut seen = vec![false; spots.len()];
        let mut to_do = vec![0];
        while let Some(at) = to_do.pop() {
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            for (right, down) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                to_do.extend(beside(&spots, at, right, down));
            }
        }
        assert_eq!(seen.iter().filter(|seen| !**seen).count(), 0);
        // Right from the last column goes to the next page.
        assert_eq!(spots[beside(&spots, 3, 1, 0).unwrap()].page, 1);
        assert_eq!(beside(&spots, 0, -1, 0), None);
    }
}
