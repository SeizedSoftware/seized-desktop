use desktop_capture::Capturer;

use crate::error::Error;

pub fn run() -> Result<(), Error> {
    for monitor in Capturer::connect()?.monitors() {
        println!(
            "{}\t{}x{}\tat {},{}\tscale {:.2}",
            monitor.name,
            monitor.resolution.width,
            monitor.resolution.height,
            monitor.area.x,
            monitor.area.y,
            monitor.scale(),
        );
    }
    Ok(())
}
