use super::*;
use image::{GenericImageView, ImageFormat, RgbaImage};
use lopdf::{Document, Object, dictionary};
use std::{fs, path::Path};
use tempfile::tempdir;

#[test]
fn mixed_drop_and_multiple_videos_are_rejected() -> Result<()> {
    let d = tempdir()?;
    let paths = ["a.PDF", "b.png", "a.mp4", "b.mov"].map(|name| d.path().join(name));
    for path in &paths {
        fs::write(path, [])?
    }
    assert_eq!(files::classify(&paths[..1])?, Kind::Pdf);
    assert!(files::classify(&paths[..2]).is_err());
    assert!(files::classify(&paths[2..]).is_err());
    Ok(())
}

#[test]
fn split_preserves_pixels_and_previous_exports() -> Result<()> {
    let dir = tempdir()?;
    let src = dir.path().join("café.png");
    let img = RgbaImage::from_fn(7, 3, |x, y| image::Rgba([x as u8, y as u8, 50, 128]));
    img.save(&src)?;
    let original = fs::read(&src)?;
    let opts = ImageOptions {
        slices: 3,
        ..Default::default()
    };
    let paths = files::convert(&src, dir.path(), &opts)?;
    let mut x = 0;
    for p in &paths {
        let slice = image::open(p)?.into_rgba8();
        for (i, j, pixel) in slice.enumerate_pixels() {
            assert_eq!(*pixel, img[(x + i, j)]);
        }
        x += slice.width();
    }
    assert_eq!(x, 7);
    fs::write(&paths[0], b"keep")?;
    let more = files::convert(&src, dir.path(), &opts)?;
    assert_ne!(paths[0], more[0]);
    assert_eq!(fs::read(&paths[0])?, b"keep");
    assert_eq!(fs::read(&src)?, original);
    Ok(())
}

#[test]
fn rotate_resize_convert_and_flatten_alpha() -> Result<()> {
    let dir = tempdir()?;
    let src = dir.path().join("image.png");
    RgbaImage::new(40, 20).save(&src)?;
    for format in [
        ImageFormat::WebP,
        ImageFormat::Jpeg,
        ImageFormat::Tiff,
        ImageFormat::Bmp,
    ] {
        let opts = ImageOptions {
            format,
            max_edge: 20,
            turns: 3,
            ..Default::default()
        };
        let p = files::convert(&src, dir.path(), &opts)?.remove(0);
        let image = image::open(&p)?;
        assert_eq!(image.dimensions(), (10, 20));
        if format == ImageFormat::Jpeg {
            assert!(image.get_pixel(0, 0)[0] > 250)
        }
    }
    Ok(())
}

fn fixture(p: &Path, n: i64) -> Result<()> {
    let mut doc = Document::with_version("1.5");
    let pages = doc.new_object_id();
    let mut kids = Vec::new();
    for i in 0..n {
        let id = doc.add_object(dictionary! {"Type"=>"Page","Parent"=>pages,"Marker"=>n*10+i});
        kids.push(Object::Reference(id));
    }
    doc.objects.insert(pages,dictionary!{"Type"=>"Pages","Kids"=>kids,"Count"=>n,"Rotate"=>90,"MediaBox"=>vec![0.into(),0.into(),595.into(),842.into()]}.into());
    let catalog = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
    doc.trailer.set("Root", catalog);
    doc.save(p)?;
    Ok(())
}

#[test]
fn merge_range_and_inherited_rotation() -> Result<()> {
    let dir = tempdir()?;
    let paths = ["A.pdf", "B.pdf"].map(|p| dir.path().join(p));
    fixture(&paths[0], 2)?;
    fixture(&paths[1], 1)?;
    let merged = pdf::export(&paths, dir.path(), Pdf::Merge, 1, 1)?;
    let read = |path: &Path| -> Result<Vec<i64>> {
        let doc = Document::load(path)?;
        Ok(doc
            .get_pages()
            .values()
            .map(|&id| {
                doc.get_object(id)
                    .unwrap()
                    .as_dict()
                    .unwrap()
                    .get(b"Marker")
                    .unwrap()
                    .as_i64()
                    .unwrap()
            })
            .collect())
    };
    assert_eq!(read(&merged)?, vec![20, 21, 10]);
    let source = std::slice::from_ref(&merged);
    let extracted = pdf::export(source, dir.path(), Pdf::Extract, 2, 3)?;
    assert_eq!(read(&extracted)?, vec![21, 10]);
    assert!(pdf::export(source, dir.path(), Pdf::Extract, 2, 4).is_err());
    let rotated = Document::load(pdf::export(source, dir.path(), Pdf::Rotate, 1, 1)?)?;
    for &id in rotated.get_pages().values() {
        assert_eq!(
            rotated
                .get_object(id)?
                .as_dict()?
                .get(b"Rotate")?
                .as_i64()?,
            180
        );
    }
    assert_eq!(read(&paths[0])?, vec![20, 21]);
    Ok(())
}

#[test]
fn malformed_input_leaves_no_export() -> Result<()> {
    let dir = tempdir()?;
    let bad = dir.path().join("broken.png");
    fs::write(&bad, b"invalid")?;
    assert!(files::convert(&bad, dir.path(), &ImageOptions::default()).is_err());
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg on PATH"]
fn local_video_becomes_gif() -> Result<()> {
    use image::AnimationDecoder;
    let dir = tempdir()?;
    let input = dir.path().join("clip.mp4");
    assert!(
        std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x240:rate=12:duration=3"
            ])
            .arg(&input)
            .status()?
            .success()
    );
    let out = media::gif(&input, dir.path(), 1, 1, 160, 10)?;
    let gif = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(fs::File::open(out)?))?;
    let frames = gif.into_frames().collect_frames()?;
    assert_eq!(frames.len(), 10);
    assert_eq!(frames[0].buffer().dimensions(), (160, 120));
    Ok(())
}

#[test]
fn images_make_one_pdf_with_ordered_pages() -> Result<()> {
    let dir = tempdir()?;
    let paths = ["wide.png", "portrait.png"].map(|p| dir.path().join(p));
    RgbaImage::new(24, 12).save(&paths[0])?;
    RgbaImage::new(12, 24).save(&paths[1])?;
    let doc = Document::load(pdf::images(&paths, dir.path())?)?;
    let pages = doc.get_pages();
    assert_eq!(pages.len(), 2);
    for (n, id) in pages {
        let bounds = doc
            .get_object(id)?
            .as_dict()?
            .get(b"MediaBox")?
            .as_array()?;
        assert_eq!(bounds[2].as_i64()?, if n == 1 { 842 } else { 595 });
        assert_eq!(doc.get_page_images(id)?.len(), 1);
    }
    Ok(())
}
