//! What WizLab does, without a window. The desktop app draws on top of this, and so can another one (Android):
//! nothing here knows about screens, and nothing keeps running unless it is called.

pub mod download;
pub mod files;
pub mod images;
pub mod privacy;
pub mod proc;
pub mod qr;
pub mod recipe;
pub mod update;
pub mod video;
pub mod watch;

pub use files::{Policy, Res};
pub use image::{DynamicImage, RgbaImage};
