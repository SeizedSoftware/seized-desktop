//! Brings files to a phone on the same network: to the LocalSend app, or to any
//! browser through a link.

mod discovery;
mod local_send;
mod server;

use std::{
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use desktop_core::{
    Frame, Size,
    send::{Courier, News, Offer, Report},
};
use qrcode::{Color, QrCode};

use self::{local_send::About, server::Server};
use crate::secret;

/// One of the files to send.
pub struct Parcel {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

impl Parcel {
    pub fn new(path: PathBuf) -> io::Result<Self> {
        let about = path.metadata()?;
        if !about.is_file() {
            return Err(io::Error::other("it is not a file"));
        }
        let name = path.file_name().unwrap_or_default();
        Ok(Self {
            name: name.to_string_lossy().into_owned(),
            size: about.len(),
            path,
        })
    }
}

/// Where news goes. Nobody listens at first.
#[derive(Clone, Default)]
struct Reporter(Arc<Mutex<Option<Report>>>);

impl Reporter {
    fn tell(&self, news: News) {
        let report = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(report) = report.as_ref() {
            report(news);
        }
    }
}

pub struct Post {
    parcels: Arc<Vec<Parcel>>,
    about: About,
    server: Server,
    reporter: Reporter,
    /// Set to stop the last send.
    stop: Mutex<Arc<AtomicBool>>,
}

impl Post {
    /// From now on the files can be fetched, until the program ends.
    pub fn open(parcels: Vec<Parcel>) -> io::Result<Self> {
        let parcels = Arc::new(parcels);
        let reporter = Reporter::default();
        let mut about = About::me(secret::new()?);
        let server = Server::open(
            &mut about,
            Arc::clone(&parcels),
            reporter.clone(),
            secret::new()?,
        )?;
        Ok(Self {
            parcels,
            about,
            server,
            reporter,
            stop: Mutex::default(),
        })
    }

    fn new_stop(&self) -> Arc<AtomicBool> {
        let mut stop = self.stop.lock().unwrap_or_else(PoisonError::into_inner);
        stop.store(true, Ordering::Relaxed);
        *stop = Arc::default();
        Arc::clone(&stop)
    }
}

impl Courier for Post {
    fn offer(&self) -> Offer {
        let files = self.parcels.iter();
        let link = self.server.link();
        Offer {
            files: files.map(|one| (one.name.clone(), one.size)).collect(),
            link: link.and_then(|link| Some((link.clone(), picture(&link)?))),
        }
    }

    fn listen(&self, report: Report) {
        *self
            .reporter
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(report);
        let (about, reporter) = (self.about.clone(), self.reporter.clone());
        // Without it, the link still works.
        thread::spawn(move || discovery::run(&about, &reporter));
    }

    fn send(&self, device: &str, code: Option<&str>) {
        let stop = self.new_stop();
        let (parcels, about) = (Arc::clone(&self.parcels), self.about.clone());
        let reporter = self.reporter.clone();
        let (device, code) = (device.to_owned(), code.map(str::to_owned));
        thread::spawn(move || {
            local_send::send(
                &device,
                code.as_deref(),
                &about,
                &parcels,
                &stop,
                |progress| {
                    if !stop.load(Ordering::Relaxed) {
                        reporter.tell(News::Progress(progress));
                    }
                },
            );
        });
    }

    fn cancel(&self) {
        self.new_stop();
    }
}

/// A QR code, with the space around it that cameras need.
fn picture(link: &str) -> Option<Frame> {
    const MODULE: usize = 8;
    const SPACE: usize = 3;
    let code = QrCode::new(link).ok()?;
    let (width, colors) = (code.width(), code.to_colors());
    let side = (width + 2 * SPACE) * MODULE;
    let pixels = (0..side * side).flat_map(|pixel| {
        let (x, y) = (pixel % side / MODULE, pixel / side / MODULE);
        let inside = |at: usize| at.checked_sub(SPACE).filter(|at| *at < width);
        let module = inside(x).zip(inside(y)).map(|(x, y)| colors[y * width + x]);
        let shade = if module == Some(Color::Dark) { 18 } else { 245 };
        [shade, shade, shade, 255]
    });
    let size = Size::new(side as u32, side as u32);
    Frame::from_rgba(size, pixels.collect()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_can_be_read() {
        let link = "http://192.168.1.20:53317/abc";
        let picture = picture(link).unwrap();
        assert_eq!(crate::qr::read(&picture), [link]);
    }
}
