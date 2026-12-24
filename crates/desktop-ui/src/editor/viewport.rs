//! Where the screenshot is on the screen.

use desktop_annotate::Point as Pixel;
use desktop_core::Size as Pixels;
use iced::{Point, Rectangle, Size};

/// A small screenshot is enlarged until its longest side is this long, so
/// there is room to draw.
const COMFORTABLE: f32 = 480.0;

/// Converts between the screen and the screenshot's own pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    corner: Point,
    /// Logical pixels on the screen per pixel of the screenshot.
    zoom: f32,
    pixels: Pixels,
}

impl Viewport {
    /// Centres the screenshot in `space`: at its real size when that fits,
    /// smaller when it does not. `scale` is that of the monitor.
    ///
    /// `margin` is how many pixels have to stay free around it.
    pub fn fit(pixels: Pixels, margin: u32, scale: f32, space: Size) -> Self {
        let width = (pixels.width.max(1) + 2 * margin) as f32;
        let height = (pixels.height.max(1) + 2 * margin) as f32;
        let largest = (space.width / width).min(space.height / height);
        let wanted = (1.0 / scale).max(COMFORTABLE / width.max(height));
        let zoom = wanted.min(largest).max(f32::EPSILON);
        Self {
            corner: Point::new(
                ((space.width - pixels.width as f32 * zoom) / 2.0).round(),
                ((space.height - pixels.height as f32 * zoom) / 2.0).round(),
            ),
            zoom,
            pixels,
        }
    }

    pub fn area(&self) -> Rectangle {
        let size = Size::new(
            self.pixels.width as f32 * self.zoom,
            self.pixels.height as f32 * self.zoom,
        );
        Rectangle::new(self.corner, size)
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// The pixel under a place on the screen, kept inside the screenshot.
    pub fn to_pixel(self, place: Point) -> Pixel {
        Pixel::new(
            ((place.x - self.corner.x) / self.zoom).clamp(0.0, self.pixels.width as f32),
            ((place.y - self.corner.y) / self.zoom).clamp(0.0, self.pixels.height as f32),
        )
    }

    pub fn to_screen(self, pixel: Pixel) -> Point {
        Point::new(
            self.corner.x + pixel.x * self.zoom,
            self.corner.y + pixel.y * self.zoom,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACE: Size = Size::new(1000.0, 800.0);

    #[test]
    fn shows_the_real_size_when_it_fits() {
        assert_eq!(
            Viewport::fit(Pixels::new(600, 400), 0, 1.0, SPACE).zoom(),
            1.0
        );
        assert_eq!(
            Viewport::fit(Pixels::new(1200, 900), 0, 2.0, SPACE).zoom(),
            0.5
        );
    }

    #[test]
    fn a_margin_stays_free() {
        let viewport = Viewport::fit(Pixels::new(1000, 400), 100, 1.0, SPACE);
        let area = viewport.area();
        assert!((area.x - viewport.zoom() * 100.0).abs() <= 1.0);
        assert!((area.x * 2.0 + area.width - SPACE.width).abs() <= 1.0);
    }

    #[test]
    fn shrinks_large_and_enlarges_tiny_screenshots() {
        assert_eq!(
            Viewport::fit(Pixels::new(4000, 800), 0, 1.0, SPACE).zoom(),
            0.25
        );
        assert_eq!(
            Viewport::fit(Pixels::new(120, 40), 0, 1.0, SPACE).zoom(),
            4.0
        );
    }

    #[test]
    fn a_place_survives_the_round_trip_and_stays_inside() {
        let viewport = Viewport::fit(Pixels::new(2000, 800), 0, 1.0, SPACE);
        let pixel = Pixel::new(1500.0, 600.0);
        assert_eq!(viewport.to_pixel(viewport.to_screen(pixel)), pixel);
        assert_eq!(
            viewport.to_pixel(Point::new(-50.0, 9999.0)),
            Pixel::new(0.0, 800.0)
        );
    }
}
