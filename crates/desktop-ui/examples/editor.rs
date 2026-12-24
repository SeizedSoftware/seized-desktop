//! Opens the editor on a PNG and saves the result next to it, to work on the
//! editor without taking a screenshot each time:
//!
//! `cargo run -p desktop-ui --example editor picture.png [monitor]`

use std::{env, error::Error, fs::File, io::BufReader, path::PathBuf};

use desktop_core::{Frame, Size, desktop::Monitor, geometry::Rect};

fn main() -> Result<(), Box<dyn Error>> {
    let path = PathBuf::from(env::args_os().nth(1).ok_or("name a PNG file")?);
    let mut decoder = png::Decoder::new(BufReader::new(File::open(&path)?));
    decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut pixels = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or("the picture is too large")?
    ];
    let info = reader.next_frame(&mut pixels)?;
    pixels.truncate(info.buffer_size());
    let frame = Frame::from_rgba(Size::new(info.width, info.height), pixels)?;

    let monitor = env::args().nth(2).map(|name| Monitor {
        name,
        area: Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        resolution: Size::new(1, 1),
    });

    let helpers = desktop_ui::editor::Helpers {
        find_private: |_| Ok(Vec::new()),
        copied_picture: || Err("not in this example".to_owned()),
    };
    let Some((drawing, finish)) =
        desktop_ui::editor::edit(&frame, monitor.as_ref(), None, helpers)?
    else {
        println!("discarded");
        return Ok(());
    };
    let result = desktop_annotate::render(&frame, &drawing)?;
    let saved = path.with_extension("edited.png");
    let mut encoder = png::Encoder::new(
        File::create(&saved)?,
        result.size().width,
        result.size().height,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header()?.write_image_data(result.pixels())?;
    println!("{finish:?}: {}", saved.display());
    Ok(())
}
