//! Finds the lines of text in a part of a screenshot, to mark whole words
//! instead of a rough box.

use desktop_core::{Area, Frame};

use crate::geometry::Bounds;

/// How far above and below the dragged box a line may reach, in pixels.
const REACH: u32 = 80;

/// How far beside the box a word may go on.
const WORD: u32 = 400;

/// A colour differs this much from the background before it counts as ink.
const INK: i32 = 60;

/// Fewer rows than this are a rule or dust, not letters.
const LOWEST: u32 = 4;

/// The boxes around the words that `area` touches, one for each line. Without
/// any text that is `area` itself.
pub fn text_lines(frame: &Frame, area: Area) -> Vec<Bounds> {
    let size = frame.size();
    let top = area.y.saturating_sub(REACH);
    let end = (area.y + area.height + REACH).min(size.height);
    let background = background(frame, area);
    let is_ink = |x: u32, y: u32| {
        frame.pixel(x, y).is_some_and(|pixel| {
            let sides = pixel.iter().zip(background).take(3);
            sides.map(|(a, b)| (i32::from(*a) - b).abs()).sum::<i32>() > INK
        })
    };

    let columns = area.x..area.x + area.width;
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for y in top..end {
        if !columns.clone().any(|x| is_ink(x, y)) {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.1 == y => run.1 = y + 1,
            _ => runs.push((y, y + 1)),
        }
    }
    let lines: Vec<_> = runs
        .into_iter()
        .filter(|&(from, to)| from < area.y + area.height && to > area.y)
        // A picture has no empty rows, so it seems to go on beyond the box.
        .map(|(from, to)| {
            if to - from > REACH {
                (from.max(area.y), to.min(area.y + area.height))
            } else {
                (from, to)
            }
        })
        .filter(|(from, to)| to - from >= LOWEST)
        .filter_map(|(from, to)| {
            let is_filled = |x: &u32| (from..to).any(|y| is_ink(*x, y));
            let left = columns.clone().find(is_filled)?;
            let right = columns.clone().rev().find(is_filled)?;
            // The space between words is wider than that between letters.
            let gap = ((to - from) * 27 / 100).max(2);
            let left = follow(
                (left.saturating_sub(WORD)..left).rev(),
                left,
                gap,
                is_filled,
            );
            let limit = (right + WORD).min(size.width);
            let right = follow(right + 1..limit, right, gap, is_filled);
            // The words beside the box can have longer letters, such as a q.
            let is_row = |y: &u32| (left..=right).any(|x| is_ink(x, *y));
            let longest = (to - from) / 2;
            let above = (from.saturating_sub(longest)..from).rev();
            let above = above.take_while(is_row).count() as u32;
            let below = (to..(to + longest).min(size.height)).take_while(is_row);
            let (from, to) = (from - above, to + below.count() as u32);
            let margin = ((to - from) as f32 * 0.14).max(2.0);
            Some(Bounds {
                left: left as f32 - margin,
                top: from as f32 - margin,
                right: right as f32 + 1.0 + margin,
                bottom: to as f32 + margin,
            })
        })
        .collect();
    if lines.is_empty() {
        return vec![Bounds {
            left: area.x as f32,
            top: area.y as f32,
            right: (area.x + area.width) as f32,
            bottom: (area.y + area.height) as f32,
        }];
    }
    lines
}

/// The last filled column before a gap that is too wide.
fn follow(
    columns: impl Iterator<Item = u32>,
    start: u32,
    gap: u32,
    is_filled: impl Fn(&u32) -> bool,
) -> u32 {
    let mut last = start;
    for x in columns {
        if x.abs_diff(last) > gap + 1 {
            break;
        }
        if is_filled(&x) {
            last = x;
        }
    }
    last
}

/// The colour that is there most, in the box and a little around it.
fn background(frame: &Frame, area: Area) -> [i32; 4] {
    const AROUND: u32 = 12;
    // Nearly the same colours count as one.
    let mut groups = vec![(0_i32, [0_i32; 4]); 4096];
    let rows = area.y.saturating_sub(AROUND)..area.y + area.height + AROUND;
    for y in rows {
        for x in area.x..area.x + area.width {
            let Some(pixel) = frame.pixel(x, y) else {
                continue;
            };
            let [red, green, blue, _] = pixel.map(|side| usize::from(side >> 4));
            let (count, sum) = &mut groups[red << 8 | green << 4 | blue];
            *count += 1;
            for (sum, side) in sum.iter_mut().zip(pixel) {
                *sum += i32::from(side);
            }
        }
    }
    let most = groups.into_iter().max_by_key(|(count, _)| *count);
    let (count, sum) = most.unwrap_or_default();
    sum.map(|side| side / count.max(1))
}

#[cfg(test)]
mod tests {
    use desktop_core::Size;

    use super::*;

    /// Two lines of "letters" of 4 by 10, at 20 and at 50. A word has three.
    fn page() -> Frame {
        let pixels = (0..200 * 80_u32).flat_map(|n| {
            let (x, y) = (n % 200, n / 200);
            let in_line = (20..30).contains(&y) || (50..60).contains(&y);
            // Letters are 6 apart and words 30.
            let in_letter = (10..190).contains(&x) && (x - 10) % 30 < 18 && (x - 10) % 30 % 6 < 4;
            let shade = if in_line && in_letter { 20 } else { 240 };
            [shade, shade, shade, 255]
        });
        Frame::from_rgba(Size::new(200, 80), pixels.collect()).unwrap()
    }

    fn area(x: u32, y: u32, width: u32, height: u32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_flat_drag_marks_the_whole_height_and_whole_words() {
        let lines = text_lines(&page(), area(17, 25, 30, 1));
        let [line] = lines[..] else {
            panic!("one line, not {lines:?}");
        };
        // The first two words, with a margin of 2.
        assert_eq!((line.left, line.right), (8.0, 58.0));
        assert_eq!((line.top, line.bottom), (18.0, 32.0));
    }

    #[test]
    fn every_line_gets_its_own_box() {
        let lines = text_lines(&page(), area(12, 22, 100, 34));
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[1].top, lines[1].bottom), (48.0, 62.0));
    }

    #[test]
    fn without_text_it_is_the_box_itself() {
        let lines = text_lines(&page(), area(30, 34, 40, 10));
        assert_eq!(lines.len(), 1);
        assert_eq!((lines[0].left, lines[0].bottom), (30.0, 44.0));
    }

    #[test]
    fn a_long_letter_further_on_makes_the_mark_higher() {
        let mut pixels = page().pixels().to_vec();
        // A tail of 3 rows below the second letter of the first word.
        for y in 30..33 {
            let at = (y * 200 + 17) * 4;
            pixels[at..at + 3].fill(20);
        }
        let page = Frame::from_rgba(Size::new(200, 80), pixels).unwrap();
        let lines = text_lines(&page, area(11, 25, 2, 1));
        assert_eq!((lines[0].top, lines[0].bottom), (18.0, 35.0));
    }
}
