//! Ways to write a colour.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Hex,
    Rgb,
    Hsl,
}

impl Format {
    pub fn next(self) -> Self {
        match self {
            Self::Hex => Self::Rgb,
            Self::Rgb => Self::Hsl,
            Self::Hsl => Self::Hex,
        }
    }

    /// As CSS writes it.
    pub fn write(self, color: [u8; 3]) -> String {
        let [red, green, blue] = color;
        match self {
            Self::Hex => format!("#{red:02x}{green:02x}{blue:02x}"),
            Self::Rgb => format!("rgb({red}, {green}, {blue})"),
            Self::Hsl => {
                let (hue, saturation, lightness) = hsl(color);
                format!("hsl({hue}, {saturation}%, {lightness}%)")
            }
        }
    }
}

/// Degrees, and two percentages.
fn hsl(color: [u8; 3]) -> (u32, u32, u32) {
    let [red, green, blue] = color.map(|channel| f32::from(channel) / 255.0);
    let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
    let (sum, range) = (most + least, most - least);
    if range == 0.0 {
        return (0, 0, percent(most));
    }
    let sixth = if most == red {
        ((green - blue) / range).rem_euclid(6.0)
    } else if most == green {
        (blue - red) / range + 2.0
    } else {
        (red - green) / range + 4.0
    };
    let saturation = range / (1.0 - (sum - 1.0).abs());
    let hue = (sixth * 60.0).round() as u32 % 360;
    (hue, percent(saturation), percent(sum / 2.0))
}

fn percent(part: f32) -> u32 {
    (part * 100.0).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_written_as_in_css() {
        let signal = [0xff, 0x5a, 0x5f];
        assert_eq!(Format::Hex.write(signal), "#ff5a5f");
        assert_eq!(Format::Rgb.write(signal), "rgb(255, 90, 95)");
        assert_eq!(Format::Hsl.write(signal), "hsl(358, 100%, 68%)");
    }

    #[test]
    fn hues_go_around_the_circle_and_grey_has_none() {
        for (color, expected) in [
            ([255, 0, 0], (0, 100, 50)),
            ([0, 255, 0], (120, 100, 50)),
            ([0, 0, 255], (240, 100, 50)),
            ([255, 0, 1], (0, 100, 50)),
            ([128, 128, 128], (0, 0, 50)),
            ([0, 0, 0], (0, 0, 0)),
        ] {
            assert_eq!(hsl(color), expected, "{color:?}");
        }
    }
}
