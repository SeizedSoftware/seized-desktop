use iced::{Point, Rectangle, Size};

/// The thickness of the frame, and how far it stays from the region.
pub const OUTLINE: f32 = 2.0;

/// The panel with the button.
pub const CONTROLS: Size = Size::new(400.0, 44.0);

/// Between the region and the panel.
const GAP: f32 = 10.0;

/// Where the panel fits next to the region: below, above, right or left of it.
/// `None` when it would end up in the recording.
pub fn controls(region: Rectangle, screen: Size) -> Option<Point> {
    let (right, bottom) = (region.x + region.width, region.y + region.height);
    let x = (right - CONTROLS.width).clamp(0.0, screen.width - CONTROLS.width);
    let y = (bottom - CONTROLS.height).clamp(0.0, screen.height - CONTROLS.height);
    [
        Point::new(x, bottom + GAP),
        Point::new(x, region.y - GAP - CONTROLS.height),
        Point::new(right + GAP, y),
        Point::new(region.x - GAP - CONTROLS.width, y),
    ]
    .into_iter()
    .find(|corner| Rectangle::new(*corner, CONTROLS).is_within(&Rectangle::with_size(screen)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_is_never_in_the_recording() {
        let screen = Size::new(1000.0, 800.0);
        for (x, y, width, height, fits) in [
            (100.0, 100.0, 300.0, 200.0, true),
            (0.0, 0.0, 20.0, 800.0, true),
            (0.0, 700.0, 1000.0, 100.0, true),
            (700.0, 0.0, 300.0, 800.0, true),
            (0.0, 0.0, 1000.0, 800.0, false),
        ] {
            let region = Rectangle::new(Point::new(x, y), Size::new(width, height));
            let corner = controls(region, screen);
            assert_eq!(corner.is_some(), fits);
            if let Some(corner) = corner {
                assert!(!Rectangle::new(corner, CONTROLS).intersects(&region));
            }
        }
    }
}
