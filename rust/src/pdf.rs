use crate::{
    Result,
    files::{publish, stem},
};
use lopdf::{Document, Object, ObjectId, dictionary};
use std::{
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pdf {
    Merge,
    Extract,
    Rotate,
    Compress,
    Text,
}

fn load(path: &Path) -> Result<Document> {
    let doc = Document::load(path)?;
    if doc.is_encrypted() {
        return Err("Choose an unlocked PDF copy.".into());
    }
    if doc.get_pages().is_empty() {
        return Err("No pages found in this PDF.".into());
    }
    Ok(doc)
}

// Retain each page tree so inherited sizes, rotations and resources stay intact.
fn merge(paths: &[PathBuf]) -> Result<Document> {
    if paths.len() < 2 {
        return Err("Add at least two PDFs to merge.".into());
    }
    let mut out = Document::with_version("1.7");
    let root = out.new_object_id();
    let mut kids = Vec::new();
    let mut count = 0i64;
    for p in paths {
        let mut doc = load(p)?;
        doc.renumber_objects_with(out.max_id + 1);
        count += doc.get_pages().len() as i64;
        let pages = doc.catalog()?.get(b"Pages")?.as_reference()?;
        doc.get_object_mut(pages)?
            .as_dict_mut()?
            .set("Parent", root);
        kids.push(Object::Reference(pages));
        out.max_id = doc.max_id;
        out.objects.append(&mut doc.objects);
    }
    out.objects.insert(
        root,
        dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>count}.into(),
    );
    let catalog = out.add_object(dictionary! {"Type"=>"Catalog","Pages"=>root});
    out.trailer.set("Root", catalog);
    out.prune_objects();
    Ok(out)
}

fn rotation(doc: &Document, mut id: ObjectId) -> Result<i64> {
    for _ in 0..100 {
        let node = doc.get_object(id)?.as_dict()?;
        if let Ok(value) = node.get(b"Rotate") {
            return Ok(doc.dereference(value)?.1.as_i64()?.rem_euclid(360));
        }
        let Ok(parent) = node.get(b"Parent") else {
            return Ok(0);
        };
        id = parent.as_reference()?;
    }
    Err("Invalid PDF page hierarchy.".into())
}

pub fn export(paths: &[PathBuf], dir: &Path, action: Pdf, from: u32, to: u32) -> Result<PathBuf> {
    let first = paths.first().ok_or("Choose a PDF.")?;
    if paths.len() > 1 && action != Pdf::Merge {
        return Err("Choose a single PDF for this action.".into());
    }
    let mut doc = if action == Pdf::Merge {
        merge(paths)?
    } else {
        load(first)?
    };
    let pages = doc.get_pages();
    let mut temp = NamedTempFile::new_in(dir)?;
    match action {
        Pdf::Extract => {
            if from == 0 || from > to || !pages.contains_key(&to) {
                return Err(format!("Enter a valid range between 1 and {}.", pages.len()).into());
            }
            let remove = pages
                .keys()
                .copied()
                .filter(|n| !(from..=to).contains(n))
                .collect::<Vec<_>>();
            doc.delete_pages(&remove);
            doc.prune_objects();
        }
        Pdf::Rotate => {
            for &id in pages.values() {
                let angle = (rotation(&doc, id)? + 90) % 360;
                doc.get_object_mut(id)?.as_dict_mut()?.set("Rotate", angle);
            }
        }
        Pdf::Compress => {
            doc.prune_objects();
            doc.compress();
        }
        Pdf::Text => {
            let text = doc.extract_text(&pages.keys().copied().collect::<Vec<_>>())?;
            if text.trim().is_empty() {
                return Err("No selectable text found. This PDF may need OCR.".into());
            }
            temp.write_all(text.as_bytes())?;
            return publish(temp, dir, &stem(first), "txt");
        }
        Pdf::Merge => {}
    }
    doc.save_to(&mut temp)?;
    if action == Pdf::Compress && temp.as_file().metadata()?.len() >= first.metadata()?.len() {
        return Err("Already optimized. No smaller copy could be made.".into());
    }
    publish(temp, dir, &stem(first), "pdf")
}

// Keep images at their original pixel resolution, scaling only the PDF drawing matrix.
pub fn images(paths: &[PathBuf], dir: &Path) -> Result<PathBuf> {
    use lopdf::Stream;
    let first = paths.first().ok_or("Choose an image.")?;
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let mut kids = Vec::new();
    for p in paths {
        let source = crate::files::decode(p)?;
        let (w, h) = (source.width(), source.height());
        let (pw, ph) = if w > h {
            (842_i64, 595_i64)
        } else {
            (595, 842)
        };
        let scale = ((pw - 48) as f64 / w as f64).min((ph - 48) as f64 / h as f64);
        let (width, height) = (w as f64 * scale, h as f64 * scale);
        let (x, y) = ((pw as f64 - width) / 2., (ph as f64 - height) / 2.);
        let mut data = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 92)
            .encode_image(&crate::files::white_background(&source))?;
        let image = doc.add_object(Stream::new(
            dictionary! {
                "Type"=>"XObject","Subtype"=>"Image","Width"=>w as i64,"Height"=>h as i64,
                "ColorSpace"=>"DeviceRGB","BitsPerComponent"=>8,"Filter"=>"DCTDecode"
            },
            data,
        ));
        let draw = format!("q {width:.4} 0 0 {height:.4} {x:.4} {y:.4} cm /Photo Do Q");
        let content = doc.add_object(Stream::new(dictionary! {}, draw.into_bytes()));
        let page = doc.add_object(dictionary! {
            "Type"=>"Page","Parent"=>pages,"MediaBox"=>vec![0.into(),0.into(),pw.into(),ph.into()],
            "Contents"=>content,"Resources"=>dictionary!{"XObject"=>dictionary!{"Photo"=>image}}
        });
        kids.push(Object::Reference(page));
    }
    doc.objects.insert(
        pages,
        dictionary! {"Type"=>"Pages","Count"=>paths.len() as i64,"Kids"=>kids}.into(),
    );
    let catalog = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
    doc.trailer.set("Root", catalog);
    let mut file = NamedTempFile::new_in(dir)?;
    doc.save_to(&mut file)?;
    publish(file, dir, &stem(first), "pdf")
}
