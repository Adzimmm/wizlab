// Pack the wizard artwork into the platforms' native multi-resolution icon formats.
use image::{
    ExtendedColorType, ImageFormat,
    codecs::ico::{IcoEncoder, IcoFrame},
};
use std::{
    fs::File,
    io::{Cursor, Write},
    path::PathBuf,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Pass an output directory")?,
    );
    std::fs::create_dir_all(&out)?;
    let logo = image::load_from_memory(include_bytes!("../assets/wizard.png"))?;
    let mut frames = Vec::new();
    let mut mac = Vec::new();
    for (n, tag) in [
        (16, "icp4"),
        (32, "icp5"),
        (48, ""),
        (64, "icp6"),
        (128, "ic07"),
        (256, "ic08"),
        (512, "ic09"),
        (1024, "ic10"),
    ] {
        let mut data = Cursor::new(Vec::new());
        logo.resize_exact(n, n, image::imageops::FilterType::Lanczos3)
            .into_rgba8()
            .write_to(&mut data, ImageFormat::Png)?;
        let bytes = data.into_inner();
        if !tag.is_empty() {
            mac.extend_from_slice(tag.as_bytes());
            mac.extend_from_slice(&(bytes.len() as u32 + 8).to_be_bytes());
            mac.extend_from_slice(&bytes);
        }
        if n <= 256 {
            frames.push(IcoFrame::with_encoded(
                bytes,
                n,
                n,
                ExtendedColorType::Rgba8,
            )?);
        }
    }
    IcoEncoder::new(File::create_new(out.join("WizLab.ico"))?).encode_images(&frames)?;
    let mut file = File::create_new(out.join("WizLab.icns"))?;
    file.write_all(b"icns")?;
    file.write_all(&(mac.len() as u32 + 8).to_be_bytes())?;
    file.write_all(&mac)?;
    Ok(())
}
