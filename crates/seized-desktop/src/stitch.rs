//! Joins pictures of a page that scrolls into one tall picture.
//!
//! Each new picture is compared with the last one, to find how far the page has
//! moved. Parts that stand still, such as a bar at the top, do not count for that
//! and end up in the result once.

use desktop_core::{Frame, FrameError, Size};

/// Every row is compared by this many averages.
const COLUMNS: usize = 48;
/// The most one row can differ, so a picture that loads late does not outweigh
/// everything that did match.
const MOST: u32 = 24;
/// Rows may differ this much on average and still be the same.
const SAME: f32 = 5.0;
/// Looking at every third row is enough to find the distance.
const STEP: usize = 3;
/// Fewer rows with something on them prove nothing.
const PROOF: usize = 8;
/// More than this takes too much memory to edit.
pub const HIGHEST: usize = 20_000;

type Row = [u8; COLUMNS];

/// What a new picture added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Joined,
    /// Nothing in it is also in the last one: the page moved too far at once.
    Lost,
    Full,
}

pub struct Stitcher {
    size: Size,
    /// All rows so far, as pixels.
    page: Vec<u8>,
    /// The last picture with a known place, and that place.
    last: Vec<Row>,
    place: i64,
}

impl Stitcher {
    pub fn new(first: &Frame) -> Self {
        Self {
            size: first.size(),
            page: first.pixels().to_vec(),
            last: rows(first),
            place: 0,
        }
    }

    pub fn height(&self) -> usize {
        self.page.len() / self.stride()
    }

    /// `frame` must have the size of the first one.
    pub fn add(&mut self, frame: &Frame) -> Step {
        if frame.size() != self.size {
            return Step::Lost;
        }
        let next = rows(frame);
        let still = still(&self.last, &next);
        if still.0 == next.len() {
            return Step::Joined;
        }
        let Some(moved) = distance(&self.last, &next, still) else {
            return Step::Lost;
        };
        self.last = next;
        self.place += moved;
        let stride = self.stride();
        let Ok(place) = usize::try_from(self.place) else {
            // Above where the user started.
            return Step::Joined;
        };
        let end = place + frame.size().height as usize;
        if end <= self.height() {
            return Step::Joined;
        }
        if end > HIGHEST {
            return Step::Full;
        }
        // From below the part at the top that stands still. This also replaces a
        // bar at the bottom of the last picture with the page behind it.
        let from = (place + still.0) * stride;
        self.page.truncate(from);
        self.page
            .extend_from_slice(&frame.pixels()[still.0 * stride..]);
        Step::Joined
    }

    pub fn finish(self) -> Result<Frame, FrameError> {
        let height = self.height() as u32;
        Frame::from_rgba(Size::new(self.size.width, height), self.page)
    }

    fn stride(&self) -> usize {
        self.size.width as usize * 4
    }
}

fn rows(frame: &Frame) -> Vec<Row> {
    let width = frame.size().width as usize;
    let rows = frame.pixels().chunks_exact(width * 4);
    rows.map(|row| {
        let (pixels, _) = row.as_chunks::<4>();
        std::array::from_fn(|column| {
            let start = column * width / COLUMNS;
            let end = ((column + 1) * width / COLUMNS).max(start + 1);
            let sum: u32 = pixels[start..end]
                .iter()
                .map(|&[red, green, blue, _]| {
                    u32::from(red) + 2 * u32::from(green) + u32::from(blue)
                })
                .sum();
            (sum / (4 * (end - start) as u32)) as u8
        })
    })
    .collect()
}

fn columns(a: &Row, b: &Row) -> impl Iterator<Item = u32> {
    a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(*b)))
}

/// Without the two columns that differ most: a scroll bar does not move along
/// with the page.
fn difference(a: &Row, b: &Row) -> u32 {
    let (mut sum, mut most, mut second) = (0, 0, 0);
    for column in columns(a, b) {
        sum += column;
        if column > most {
            (most, second) = (column, most);
        } else if column > second {
            second = column;
        }
    }
    (sum - most - second).min(MOST)
}

/// How many rows at the top and at the bottom did not change.
fn still(last: &[Row], next: &[Row]) -> (usize, usize) {
    let same = |(a, b): &(&Row, &Row)| columns(a, b).sum::<u32>() <= 1;
    let top = last.iter().zip(next).take_while(same).count();
    let bottom = last.iter().zip(next).rev().take_while(same).count();
    (top, bottom)
}

/// How many rows the page moved up. `None` when that cannot be told.
fn distance(last: &[Row], next: &[Row], (top, bottom): (usize, usize)) -> Option<i64> {
    let end = next.len() - bottom;
    // Empty rows look the same everywhere, so they prove nothing.
    let telling: Vec<usize> = (top..end)
        .filter(|&row| {
            let (low, high) = next[row]
                .iter()
                .fold((u8::MAX, 0), |(low, high), &c| (low.min(c), high.max(c)));
            high - low > 3 || (row > top && difference(&next[row], &next[row - 1]) > 8)
        })
        .collect();
    let step = if telling.len() > PROOF * STEP * 2 {
        STEP
    } else {
        1
    };
    let telling: Vec<usize> = telling.into_iter().step_by(step).collect();

    let cost = |moved: i64| {
        let mut sum = 0;
        let mut count = 0;
        for &row in &telling {
            let before = row as i64 + moved;
            if before >= top as i64 && before < end as i64 {
                sum += difference(&next[row], &last[before as usize]);
                count += 1;
            }
        }
        // A part of what is visible has to be in both.
        (count >= PROOF.max(telling.len() / 12)).then(|| sum as f32 / count as f32)
    };
    let mut best: Option<(i64, f32)> = None;
    let reach = end.saturating_sub(top) as i64;
    // From near to far, so a page that repeats itself moved the least it could.
    for moved in (0..reach).flat_map(|moved| [moved, -moved]) {
        if let Some(cost) = cost(moved)
            && best.is_none_or(|(_, least)| cost < least - 0.2)
        {
            best = Some((moved, cost));
        }
    }
    best.filter(|(_, cost)| *cost <= SAME)
        .map(|(moved, _)| moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 96;
    const HEIGHT: usize = 200;

    /// A page with lines of "text", and empty rows between them.
    fn page(height: usize) -> Vec<[u8; WIDTH]> {
        (0..height)
            .map(|row| {
                // Scrambled, so no part of the page is like another.
                let line = (row / 10) as u32;
                std::array::from_fn(|column| {
                    let letter = (line * 64 + column as u32 / 4 + 1).wrapping_mul(0x9E37_79B1);
                    let letter = (letter ^ (letter >> 15)).wrapping_mul(0x85EB_CA77) >> 16;
                    if row % 10 < 6 && letter % 11 < 5 {
                        30
                    } else {
                        240
                    }
                })
            })
            .collect()
    }

    /// What is visible, with a bar of 20 rows at the top and one of 12 at the
    /// bottom that never move.
    fn view(page: &[[u8; WIDTH]], at: usize, bars: bool) -> Frame {
        let mut rows = page[at..at + HEIGHT].to_vec();
        if bars {
            for (row, shade) in (0..20).chain(HEIGHT - 12..HEIGHT).zip((0..).map(|n| n * 5)) {
                rows[row] = std::array::from_fn(|column| if column % 9 < 4 { shade } else { 100 });
            }
        }
        frame(&rows)
    }

    fn frame(rows: &[[u8; WIDTH]]) -> Frame {
        let pixels = rows.iter().flatten().flat_map(|&c| [c, c, c, 255]);
        let size = Size::new(WIDTH as u32, rows.len() as u32);
        Frame::from_rgba(size, pixels.collect()).unwrap()
    }

    #[test]
    fn scrolling_gives_the_whole_page() {
        let page = page(900);
        let mut stitcher = Stitcher::new(&view(&page, 0, false));
        for at in [7, 60, 60, 190, 150, 260, 400, 517] {
            assert_eq!(stitcher.add(&view(&page, at, false)), Step::Joined, "{at}");
        }
        assert_eq!(stitcher.finish().unwrap(), frame(&page[..517 + HEIGHT]));
    }

    #[test]
    fn bars_that_stand_still_are_there_once() {
        let page = page(700);
        let mut stitcher = Stitcher::new(&view(&page, 0, true));
        for at in [50, 130, 210] {
            assert_eq!(stitcher.add(&view(&page, at, true)), Step::Joined, "{at}");
        }
        let mut expected = page[..210 + HEIGHT].to_vec();
        let first = view(&page, 0, true);
        let bar = |row: usize| -> [u8; WIDTH] {
            std::array::from_fn(|x| first.pixel(x as u32, row as u32).unwrap()[0])
        };
        for (row, expected) in expected.iter_mut().enumerate().take(20) {
            *expected = bar(row);
        }
        for row in HEIGHT - 12..HEIGHT {
            expected[210 + row] = bar(row);
        }
        assert_eq!(stitcher.finish().unwrap(), frame(&expected));
    }

    #[test]
    fn a_scroll_bar_does_not_get_in_the_way() {
        let page = page(900);
        let with_bar = |at: usize| {
            let mut rows = page[at..at + HEIGHT].to_vec();
            for row in &mut rows[at / 5..at / 5 + 60] {
                row[WIDTH - 3..].fill(120);
            }
            frame(&rows)
        };
        let mut stitcher = Stitcher::new(&with_bar(0));
        for at in [110, 220, 330] {
            assert_eq!(stitcher.add(&with_bar(at)), Step::Joined, "{at}");
            assert_eq!(stitcher.height(), HEIGHT + at);
        }
    }

    #[test]
    fn after_a_jump_it_goes_on_where_it_was() {
        let page = page(1200);
        let mut stitcher = Stitcher::new(&view(&page, 0, false));
        assert_eq!(stitcher.add(&view(&page, 800, false)), Step::Lost);
        assert_eq!(stitcher.height(), HEIGHT);
        assert_eq!(stitcher.add(&view(&page, 90, false)), Step::Joined);
        assert_eq!(stitcher.height(), HEIGHT + 90);
    }

    #[test]
    fn scrolling_up_past_the_start_adds_nothing() {
        let page = page(600);
        let mut stitcher = Stitcher::new(&view(&page, 100, false));
        stitcher.add(&view(&page, 40, false));
        assert_eq!(stitcher.height(), HEIGHT);
        stitcher.add(&view(&page, 130, false));
        assert_eq!(stitcher.finish().unwrap(), frame(&page[100..330]));
    }
}
