//! Sending files to another device on the same network.

use crate::Frame;

/// A phone or computer that can receive files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Where it is. Tells devices with the same name apart.
    pub id: String,
    pub name: String,
    /// Such as `iPhone`.
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    /// Someone has to accept the files on the device.
    Asking,
    /// The device wants a code first. True when the one given was wrong.
    NeedsCode(bool),
    /// From 0 to 1.
    Sending(f32),
    Done,
    /// With the reason, as a sentence.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum News {
    Found(Device),
    /// About the last send.
    Progress(Progress),
    /// Someone who used the link has this file now.
    Fetched(String),
}

/// What there is to send.
#[derive(Debug, Clone, Default)]
pub struct Offer {
    /// With their size in bytes.
    pub files: Vec<(String, u64)>,
    /// A page to get them without an app, and its QR code.
    pub link: Option<(String, Frame)>,
}

pub type Report = Box<dyn Fn(News) + Send + Sync>;

/// Finds devices and brings files to them. Nothing here waits.
pub trait Courier: Send + Sync + 'static {
    fn offer(&self) -> Offer;
    /// Starts to look for devices.
    fn listen(&self, report: Report);
    /// Brings everything to the device with this id.
    fn send(&self, device: &str, code: Option<&str>);
    /// Stops the last send.
    fn cancel(&self);
}
