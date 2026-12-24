use std::time::Duration;

use iced::{Subscription, time};

const INTERVAL: Duration = Duration::from_millis(33);
/// Generous: on the first machine it was tested on, a picture arrives within a
/// few.
const ENOUGH: u32 = 45;

/// Redraws a window for its first moments.
///
/// iced sends large pictures to the GPU in the background, and the layer-shell
/// integration does not redraw when they have arrived.
#[derive(Default)]
pub struct Redraws(u32);

impl Redraws {
    pub fn count(&mut self) {
        self.0 += 1;
    }

    pub fn subscription(&self) -> Subscription<()> {
        if self.0 < ENOUGH {
            time::every(INTERVAL).map(|_| ())
        } else {
            Subscription::none()
        }
    }
}
