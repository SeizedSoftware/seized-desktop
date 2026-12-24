//! Finds the edges of things in a picture.

use desktop_core::{Area, Frame};

/// Smaller differences are shading, not an edge.
const EDGE: u16 = 24;

fn differ(a: [u8; 4], b: [u8; 4]) -> bool {
    let sides = a.iter().zip(b).take(3);
    sides.map(|(a, b)| u16::from(a.abs_diff(b))).sum::<u16>() > EDGE
}

/// How far the colour at this place goes on in the four directions.
pub fn around(frame: &Frame, x: u32, y: u32) -> Option<Area> {
    let here = frame.pixel(x, y)?;
    let walk = |step: &dyn Fn(u32) -> Option<(u32, u32)>| {
        let mut length = 0;
        while let Some((x, y)) = step(length + 1)
            && let Some(pixel) = frame.pixel(x, y)
            && !differ(here, pixel)
        {
            length += 1;
        }
        length
    };
    let left = walk(&|n| Some((x.checked_sub(n)?, y)));
    let right = walk(&|n| Some((x + n, y)));
    let up = walk(&|n| Some((x, y.checked_sub(n)?)));
    let down = walk(&|n| Some((x, y + n)));
    Some(Area {
        x: x - left,
        y: y - up,
        width: left + right + 1,
        height: up + down + 1,
    })
}

/// Makes a box around something as small as that thing. A box without a clear
/// background stays as it is.
pub fn shrink(frame: &Frame, area: Area) -> Area {
    let Some(background) = frame.pixel(area.x, area.y) else {
        return area;
    };
    let (right, bottom) = (area.x + area.width, area.y + area.height);
    let is_filled = |x: u32, y: u32| {
        let pixel = frame.pixel(x, y);
        pixel.is_some_and(|pixel| differ(background, pixel))
    };
    let row = |y: &u32| (area.x..right).any(|x| is_filled(x, *y));
    let column = |x: &u32| (area.y..bottom).any(|y| is_filled(*x, y));
    let edges = (
        (area.x..right).find(column),
        (area.x..right).rev().find(column),
        (area.y..bottom).find(row),
        (area.y..bottom).rev().find(row),
    );
    let (Some(left), Some(last_column), Some(top), Some(last_row)) = edges else {
        return area;
    };
    Area {
        x: left,
        y: top,
        width: last_column - left + 1,
        height: last_row - top + 1,
    }
}

#[cfg(test)]
mod tests {
    use desktop_core::Size;

    use super::*;

    fn area(x: u32, y: u32, width: u32, height: u32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    /// Grey, with a light box of 6 by 3 at 5, 4.
    fn picture() -> Frame {
        let pixels = (0..20 * 12).flat_map(|n| {
            let (x, y) = (n % 20, n / 20);
            let shade = if (5..11).contains(&x) && (4..7).contains(&y) {
                220
            } else {
                // A little noise is no edge.
                60 + (n % 3) as u8
            };
            [shade, shade, shade, 255]
        });
        Frame::from_rgba(Size::new(20, 12), pixels.collect()).unwrap()
    }

    #[test]
    fn the_pointer_measures_what_it_is_in_or_between() {
        assert_eq!(around(&picture(), 7, 5), Some(area(5, 4, 6, 3)));
        assert_eq!(around(&picture(), 2, 5), Some(area(0, 0, 5, 12)));
        assert_eq!(around(&picture(), 20, 5), None);
    }

    #[test]
    fn a_rough_box_closes_around_the_thing() {
        assert_eq!(shrink(&picture(), area(1, 1, 15, 9)), area(5, 4, 6, 3));
        assert_eq!(shrink(&picture(), area(0, 0, 4, 4)), area(0, 0, 4, 4));
    }
}
