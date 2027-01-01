//! What WizLab does, without a window. The desktop app draws on top of this, and so can another one (Android):
//! nothing here knows about screens, and nothing keeps running unless it is called.

pub mod color;
pub mod download;
pub mod files;
pub mod helper;
pub mod images;
#[cfg(target_os = "android")]
mod net;
pub mod privacy;
pub mod proc;
pub mod qr;
pub mod recipe;
pub mod threads;
pub mod gallery;
pub mod update;
pub mod video;
pub mod watch;

pub use files::{Policy, Res};
pub use image::{DynamicImage, RgbaImage};
