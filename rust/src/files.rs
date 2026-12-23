use crate::Result;
use image::{DynamicImage, GenericImageView, ImageFormat};
use std::{
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Pdf,
    Video,
    Download,
}
impl Kind {
    pub fn detect(path: &Path) -> Option<Self> {
        Some(match path.extension()?.to_str()?.to_lowercase().as_str() {
            "pdf" => Self::Pdf,
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "tif" | "tiff" | "ico" => Self::Image,
            "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" => Self::Video,
            _ => return None,
        })
    }
}

pub fn classify(paths: &[PathBuf]) -> Result<Kind> {
    let first = paths.first().ok_or("Choose at least one file.")?;
    let kind = Kind::detect(first).ok_or("Unsupported file. Choose a PDF, image or video.")?;
    for p in paths {
        if !p.is_file() {
            return Err(format!("File unavailable: {}", p.display()).into());
        }
        if Kind::detect(p) != Some(kind) {
            return Err("Use one type of file at a time. Your previous selection was kept.".into());
        }
    }
    if kind == Kind::Video && paths.len() > 1 {
        return Err("Choose just one video.".into());
    }
    Ok(kind)
}

// Stage beside the destination. Publish only a finished file, even on concurrent exports.
pub fn publish(mut temp: NamedTempFile, dir: &Path, stem: &str, ext: &str) -> Result<PathBuf> {
    temp.flush()?;
    for i in 1..=9999 {
        let suffix = if i == 1 {
            String::new()
        } else {
            format!("_{i}")
        };
        let out = dir.join(format!("{stem}_WizLab{suffix}.{ext}"));
        match temp.persist_noclobber(&out) {
            Ok(_) => return Ok(out),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => temp = e.file,
            Err(e) => return Err(e.error.into()),
        }
    }
    Err("Too many copies. Choose another folder.".into())
}

pub fn stem(p: &Path) -> String {
    p.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[derive(Clone)]
pub struct ImageOptions {
    pub format: ImageFormat,
    pub max_edge: u32,
    pub quality: u8,
    pub slices: u32,
    pub turns: u8,
}
impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            format: ImageFormat::Png,
            max_edge: 0,
            quality: 88,
            slices: 1,
            turns: 0,
        }
    }
}

pub fn decode(p: &Path) -> Result<DynamicImage> {
    use image::ImageDecoder;
    let reader = image::ImageReader::open(p)?.with_guessed_format()?;
    let mut decoder = reader.into_decoder()?;
    if decoder.total_bytes() > 512 * 1024 * 1024 {
        return Err("Image is too large (512 MB decoded limit).".into());
    }
    let orientation = decoder.orientation()?;
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok(img)
}

pub fn convert(p: &Path, dir: &Path, opts: &ImageOptions) -> Result<Vec<PathBuf>> {
    let mut img = decode(p)?;
    img = match opts.turns % 4 {
        1 => img.rotate90(),
        2 => img.rotate180(),
        3 => img.rotate270(),
        _ => img,
    };
    let (w, h) = img.dimensions();
    if opts.slices == 0 || opts.slices > w {
        return Err("Each slice needs at least one pixel.".into());
    }
    let mut saved = Vec::new();
    for n in 0..opts.slices {
        let edge = |i: u32| (u64::from(w) * u64::from(i) / u64::from(opts.slices)) as u32;
        let mut part = img.crop_imm(edge(n), 0, edge(n + 1) - edge(n), h);
        if opts.max_edge > 0 && part.width().max(part.height()) > opts.max_edge {
            part = part.resize(
                opts.max_edge,
                opts.max_edge,
                image::imageops::FilterType::Lanczos3,
            )
        }
        let mut file = NamedTempFile::new_in(dir)?;
        let ext = match opts.format {
            ImageFormat::Jpeg => {
                let rgb = white_background(&part);
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, opts.quality)
                    .encode_image(&rgb)?;
                "jpg"
            }
            format => {
                part.write_to(&mut file, format)?;
                format.extensions_str()[0]
            }
        };
        let mut name = stem(p);
        if opts.slices > 1 {
            name.push_str(&format!("_{:02}", n + 1))
        }
        saved.push(publish(file, dir, &name, ext)?);
    }
    Ok(saved)
}

pub fn white_background(part: &DynamicImage) -> image::RgbImage {
    let mut rgb = image::RgbImage::from_pixel(part.width(), part.height(), image::Rgb([255; 3]));
    for (x, y, pixel) in part.pixels() {
        let a = u32::from(pixel[3]);
        for c in 0..3 {
            rgb[(x, y)][c] = ((u32::from(pixel[c]) * a + 255 * (255 - a) + 127) / 255) as u8
        }
    }
    rgb
}
