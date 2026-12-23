#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod files;
mod launcher;
mod media;
mod pdf;
#[cfg(test)]
mod tests;
mod ui;
use eframe::egui::*;
use egui_file_dialog::FileDialog;
use files::{ImageOptions, Kind};
use pdf::Pdf;
use std::{path::PathBuf, sync::mpsc};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const LOGO: &[u8] = include_bytes!("../assets/wizard.png");

#[derive(Clone)]
struct Job {
    paths: Vec<PathBuf>,
    folder: Option<PathBuf>,
    image: ImageOptions,
    images_pdf: bool,
    pdf: Pdf,
    from: u32,
    to: u32,
    start: u32,
    seconds: u32,
    width: u32,
    fps: u32,
    link: String,
    format: &'static str,
}
impl Default for Job {
    fn default() -> Self {
        Self {
            paths: vec![],
            folder: None,
            image: ImageOptions::default(),
            images_pdf: false,
            pdf: Pdf::Compress,
            from: 1,
            to: 1,
            start: 0,
            seconds: 5,
            width: 480,
            fps: 12,
            link: String::new(),
            format: "mp4",
        }
    }
}
impl Job {
    fn run(&self, kind: Kind, mut saved: impl FnMut(PathBuf)) -> Result<()> {
        if kind != Kind::Download && files::classify(&self.paths)? != kind {
            return Err("Choose matching files.".into());
        }
        let first = self.paths.first();
        let dir = self
            .folder
            .as_deref()
            .or_else(|| first.and_then(|p| p.parent()))
            .ok_or("Choose a destination folder.")?;
        if !dir.is_dir() {
            return Err("Choose an existing destination folder.".into());
        }
        match kind {
            Kind::Image if self.images_pdf => saved(pdf::images(&self.paths, dir)?),
            Kind::Image => {
                for path in &self.paths {
                    for item in files::convert(
                        path,
                        self.folder
                            .as_deref()
                            .unwrap_or(path.parent().unwrap_or(dir)),
                        &self.image,
                    )? {
                        saved(item)
                    }
                }
            }
            Kind::Pdf => saved(pdf::export(&self.paths, dir, self.pdf, self.from, self.to)?),
            Kind::Video => saved(media::gif(
                &self.paths[0],
                dir,
                self.start,
                self.seconds,
                self.width,
                self.fps,
            )?),
            Kind::Download => saved(media::download(&self.link, dir, self.format)?),
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Tool(Kind),
    History,
}

enum Event {
    Copy(PathBuf),
    Done(std::result::Result<(), String>),
}

struct App {
    page: Page,
    query: String,
    job: Job,
    history: Vec<PathBuf>,
    wizard: TextureHandle,
    dialog: FileDialog,
    append_selection: bool,
    busy: Option<mpsc::Receiver<Event>>,
    message: Option<(bool, String)>,
    progress: usize,
    preview: Option<(PathBuf, TextureHandle)>,
    preview_rx: Option<mpsc::Receiver<(PathBuf, ColorImage)>>,
}
impl App {
    fn new(ctx: &Context) -> Self {
        ui::theme(ctx);
        let rgba = image::load_from_memory(LOGO)
            .unwrap()
            .thumbnail(500, 500)
            .into_rgba8();
        let wizard = ctx.load_texture(
            "wizard",
            ColorImage::from_rgba_unmultiplied([rgba.width() as _, rgba.height() as _], &rgba),
            TextureOptions::LINEAR,
        );
        Self {
            page: Page::Home,
            query: String::new(),
            job: Job::default(),
            history: vec![],
            wizard,
            dialog: FileDialog::new(),
            append_selection: false,
            busy: None,
            message: None,
            progress: 0,
            preview: None,
            preview_rx: None,
        }
    }
    fn launch(ctx: &Context) -> Self {
        let mut app = Self::new(ctx);
        let paths = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        if !paths.is_empty() {
            app.accept(ctx, paths, false)
        }
        app
    }
    fn go(&mut self, page: Page) {
        self.message = None;
        if let Page::Tool(kind) = page
            && self.job.paths.first().and_then(|p| Kind::detect(p)) != Some(kind)
        {
            self.job.paths.clear();
            self.preview = None;
            self.preview_rx = None;
        }
        self.query.clear();
        self.page = page;
    }
    fn accept(&mut self, ctx: &Context, paths: Vec<PathBuf>, append: bool) {
        let mut selection = if append {
            self.job.paths.clone()
        } else {
            vec![]
        };
        for p in paths {
            let p = if p.is_relative() {
                std::env::current_dir().unwrap_or_default().join(p)
            } else {
                p
            };
            if !selection.contains(&p) {
                selection.push(p)
            }
        }
        let kind = match files::classify(&selection) {
            Ok(k) => k,
            Err(e) => {
                self.message = Some((false, e.to_string()));
                return;
            }
        };
        self.job.paths = selection;
        self.go(Page::Tool(kind));
        if kind == Kind::Pdf {
            self.job.pdf = if self.job.paths.len() > 1 {
                Pdf::Merge
            } else {
                Pdf::Compress
            };
        }
        if kind == Kind::Image {
            let path = self.job.paths[0].clone();
            let (tx, rx) = mpsc::channel();
            self.preview = None;
            self.preview_rx = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                if let Ok(img) = files::decode(&path) {
                    let img = img.thumbnail(220, 160).into_rgba8();
                    let _ = tx.send((
                        path,
                        ColorImage::from_rgba_unmultiplied(
                            [img.width() as _, img.height() as _],
                            &img,
                        ),
                    ));
                    ctx.request_repaint();
                }
            });
        }
    }
    fn start(&mut self, ctx: &Context, kind: Kind) {
        let (tx, rx) = mpsc::channel();
        self.busy = Some(rx);
        self.message = None;
        self.progress = 0;
        let job = self.job.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = job.run(kind, |path| {
                let _ = tx.send(Event::Copy(path));
                ctx.request_repaint()
            });
            let _ = tx.send(Event::Done(result.map_err(|e| e.to_string())));
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &Context) {
        if let Some(rx) = &self.preview_rx
            && let Ok((p, img)) = rx.try_recv()
        {
            self.preview = Some((p, ctx.load_texture("preview", img, TextureOptions::LINEAR)));
            self.preview_rx = None;
        }
        while let Some(rx) = &self.busy {
            match rx.try_recv() {
                Ok(Event::Copy(p)) => {
                    self.history.insert(0, p);
                    self.progress += 1
                }
                Ok(Event::Done(result)) => {
                    self.busy = None;
                    self.message = Some(match result {
                        Ok(()) => (
                            true,
                            format!(
                                "Saved {} {}.",
                                self.progress,
                                if self.progress == 1 { "file" } else { "files" }
                            ),
                        ),
                        Err(e) => (
                            false,
                            format!(
                                "{}{}",
                                if self.progress > 0 {
                                    format!("{} saved before the error. ", self.progress)
                                } else {
                                    String::new()
                                },
                                e
                            ),
                        ),
                    });
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(250));
                    break;
                }
                Err(_) => {
                    self.busy = None;
                    self.message = Some((false, "Processing stopped unexpectedly.".into()))
                }
            }
        }
    }
}
impl App {
    fn frame(&mut self, ctx: &Context) {
        self.poll(ctx);
        if self.busy.is_none()
            && !matches!(self.dialog.state(), egui_file_dialog::DialogState::Open)
        {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                if self.page == Page::Home {
                    self.query.clear();
                    self.message = None;
                } else {
                    self.go(Page::Home);
                }
            }
            let paths = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            if !paths.is_empty() {
                self.accept(ctx, paths, false)
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
                self.choose(false)
            }
        }
        self.render(ctx);
        self.dialog.update(ctx);
        if let Some(p) = self.dialog.take_picked() {
            self.job.folder = Some(p);
            self.message = None
        }
        if let Some(paths) = self.dialog.take_picked_multiple() {
            let append = self.append_selection;
            self.accept(ctx, paths, append)
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.frame(ctx)
    }
}

fn main() -> eframe::Result {
    let logo = image::load_from_memory(LOGO).unwrap().resize_exact(
        128,
        128,
        image::imageops::FilterType::Lanczos3,
    );
    let icon = IconData {
        rgba: logo.into_rgba8().into_raw(),
        width: 128,
        height: 128,
    };
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([880., 560.])
            .with_min_inner_size([620., 520.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "WizLab",
        options,
        Box::new(|cc| Ok(Box::new(App::launch(&cc.egui_ctx)))),
    )
}
