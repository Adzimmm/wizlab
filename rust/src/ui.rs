use super::*;
use Color32 as C;
pub const INK: C = C::from_rgb(242, 242, 252);
pub const PURPLE: C = C::from_rgb(111, 79, 219);
pub const MUTED: C = C::from_rgb(176, 175, 199);
pub const ERROR: C = C::from_rgb(255, 143, 158);
const BG: C = C::from_rgb(16, 16, 26);
const EDGE: C = C::from_rgb(58, 57, 78);
const SURFACE: C = C::from_rgb(30, 30, 45);

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

pub fn theme(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "regular".into(),
        FontData::from_static(include_bytes!("../assets/Manrope-500.ttf")).into(),
    );
    fonts.font_data.insert(
        "display".into(),
        FontData::from_static(include_bytes!("../assets/Manrope-800.ttf")).into(),
    );
    let regular = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    regular.insert(0, "regular".into());
    let mut headings = regular.clone();
    headings.insert(0, "display".into());
    fonts
        .families
        .insert(FontFamily::Name("display".into()), headings);
    ctx.set_fonts(fonts);
    ctx.set_visuals(Visuals::dark());
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(10., 12.);
        s.spacing.button_padding = vec2(12., 8.);
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.visuals.selection.bg_fill = PURPLE;
        s.visuals.selection.stroke = Stroke::new(1.0_f32, INK);
        s.visuals.window_fill = SURFACE;
        s.visuals.panel_fill = BG;
        s.visuals.extreme_bg_color = BG;
        s.visuals.override_text_color = Some(INK);
        s.visuals.hyperlink_color = C::from_rgb(190, 169, 255);
        let w = &mut s.visuals.widgets;
        w.inactive.weak_bg_fill = C::from_rgb(50, 50, 72);
        w.hovered.weak_bg_fill = C::from_rgb(67, 63, 95);
        w.hovered.bg_stroke = Stroke::new(1.0_f32, C::from_rgb(132, 116, 199));
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, EDGE);
        for state in [&mut w.inactive, &mut w.active, &mut w.hovered, &mut w.open] {
            state.corner_radius = 8.into();
        }
    });
}

pub fn clock(p: &Painter, at: Pos2, c: C) {
    let stroke = Stroke::new(1.6_f32, c);
    p.circle_stroke(at, 8., stroke);
    p.add(Shape::line(
        vec![at - vec2(0., 4.), at, at + vec2(3., 2.)],
        stroke,
    ));
}
fn panel() -> Frame {
    Frame::new()
        .fill(SURFACE)
        .corner_radius(16)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .inner_margin(20)
}
fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        Button::new(RichText::new(label).color(C::WHITE).size(16.))
            .fill(PURPLE)
            .min_size(vec2(148., 42.))
            .corner_radius(10),
    )
    .clicked()
}
fn heading(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).font(bold(17.)));
}
fn detail(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).color(MUTED).size(14.));
}
impl App {
    pub fn choose(&mut self, append: bool) {
        self.append_selection = append;
        self.dialog.pick_multiple();
    }
    fn recent(&mut self, ui: &mut Ui) {
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if self.history.is_empty() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(38., 40.), Sense::hover());
                    clock(ui.painter(), r.center(), MUTED);
                    detail(ui, "Files you export during this session will appear here.");
                });
            }
            for path in &self.history {
                ui.horizontal(|ui| {
                    if ui.button("Show folder").clicked()
                        && let Some(parent) = path.parent()
                        && let Err(e) = open::that_detached(parent)
                    {
                        self.message = Some((false, e.to_string()));
                    }
                    ui.add(
                        Label::new(path.file_name().unwrap_or_default().to_string_lossy())
                            .truncate(),
                    )
                    .on_hover_text(path.display().to_string());
                });
            }
        });
    }
    fn selection(&mut self, ui: &mut Ui, kind: Kind) {
        ui.horizontal_wrapped(|ui| {
            heading(ui, "Source files");
            if ui.button("Open files").clicked() {
                self.choose(false)
            }
            if kind != Kind::Video && !self.job.paths.is_empty() && ui.button("Add more").clicked()
            {
                self.choose(true)
            }
        });
        if self.job.paths.is_empty() {
            detail(
                ui,
                match kind {
                    Kind::Image => "Drop PNG, JPEG, WebP, GIF, TIFF, ICO or BMP files here.",
                    Kind::Pdf => "Drop one PDF to process it or multiple PDFs to merge.",
                    _ => "Drop an MP4, MOV, AVI, MKV, M4V or WebM clip here.",
                },
            );
            return;
        }
        let mut remove = None;
        let mut up = None;
        ScrollArea::vertical()
            .id_salt("files")
            .max_height(145.)
            .show(ui, |ui| {
                for (i, path) in self.job.paths.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("Remove").clicked() {
                            remove = Some(i)
                        }
                        if (kind == Kind::Pdf || self.job.images_pdf)
                            && i > 0
                            && ui.small_button("Move up").clicked()
                        {
                            up = Some(i)
                        }
                        if let Some((p, tex)) = &self.preview
                            && p == path
                        {
                            ui.image((tex.id(), tex.size_vec2() * 0.45));
                        }
                        ui.add(
                            Label::new(path.file_name().unwrap_or_default().to_string_lossy())
                                .truncate(),
                        )
                        .on_hover_text(path.display().to_string());
                    });
                }
            });
        if let Some(i) = up {
            self.job.paths.swap(i - 1, i);
        }
        if let Some(i) = remove {
            self.job.paths.remove(i);
            if self.job.paths.len() < 2 && kind == Kind::Pdf {
                self.job.pdf = Pdf::Compress
            }
        }
    }
    fn options(&mut self, ui: &mut Ui, kind: Kind) {
        match kind {
            Kind::Image => {
                ui.checkbox(&mut self.job.images_pdf, "Combine images into one PDF");
                if self.job.images_pdf {
                    detail(
                        ui,
                        "One image per A4 page in list order. Transparent areas become white.",
                    );
                    return;
                }
                let opts = &mut self.job.image;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Save as");
                    use image::ImageFormat::*;
                    for (format, name) in [
                        (Png, "PNG"),
                        (Jpeg, "JPEG"),
                        (WebP, "WebP"),
                        (Tiff, "TIFF"),
                        (Bmp, "BMP"),
                    ] {
                        ui.selectable_value(&mut opts.format, format, name);
                    }
                });
                if opts.format == image::ImageFormat::Jpeg {
                    ui.add(Slider::new(&mut opts.quality, 1..=100).text("JPEG quality"));
                    detail(ui, "Transparent areas become white.");
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("Max edge");
                    ui.add(
                        DragValue::new(&mut opts.max_edge)
                            .range(0..=16000)
                            .suffix(" px"),
                    );
                    detail(ui, "0 keeps original size");
                    ui.label("Slices");
                    ui.add(DragValue::new(&mut opts.slices).range(1..=30));
                    if ui
                        .button(format!("Rotate  {}°", u16::from(opts.turns) * 90))
                        .clicked()
                    {
                        opts.turns = (opts.turns + 1) % 4
                    }
                });
                detail(
                    ui,
                    "Splits left to right before resizing. Animated images export the first frame only.",
                );
            }
            Kind::Pdf => {
                if self.job.paths.len() > 1 {
                    detail(
                        ui,
                        "Merge in the order above. Bookmarks and interactive forms may be lost.",
                    );
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for (action, label) in [
                            (Pdf::Compress, "Compress"),
                            (Pdf::Extract, "Extract pages"),
                            (Pdf::Rotate, "Rotate 90°"),
                            (Pdf::Text, "Export text"),
                        ] {
                            ui.selectable_value(&mut self.job.pdf, action, label);
                        }
                    });
                    match self.job.pdf {
                        Pdf::Extract => {
                            ui.horizontal(|ui| {
                                ui.label("From page");
                                ui.add(DragValue::new(&mut self.job.from).range(1..=999999));
                                ui.label("to");
                                ui.add(DragValue::new(&mut self.job.to).range(1..=999999));
                            });
                            detail(ui, "Extracting pages is not secure redaction.");
                        }
                        Pdf::Compress => detail(
                            ui,
                            "Compress document streams without lowering image quality.",
                        ),
                        Pdf::Rotate => detail(ui, "Turn every page clockwise."),
                        _ => detail(ui, "Extract selectable text to a plain text file."),
                    }
                }
            }
            Kind::Video => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Start");
                    ui.add(
                        DragValue::new(&mut self.job.start)
                            .range(0..=86400)
                            .suffix(" s"),
                    );
                    ui.label("Duration");
                    ui.add(
                        DragValue::new(&mut self.job.seconds)
                            .range(1..=30)
                            .suffix(" s"),
                    );
                    ui.label("Max width");
                    ui.add(
                        DragValue::new(&mut self.job.width)
                            .range(160..=960)
                            .suffix(" px"),
                    );
                    ui.label("FPS");
                    ui.add(DragValue::new(&mut self.job.fps).range(5..=24));
                });
                detail(ui, "Creates a looping GIF with FFmpeg.");
            }
            Kind::Download => {
                heading(ui, "Media link");
                ui.add(
                    TextEdit::singleline(&mut self.job.link)
                        .desired_width(f32::INFINITY)
                        .hint_text("https://…"),
                );
                detail(
                    ui,
                    "YouTube, TikTok, Facebook or Pinterest. Only download media you have permission to save.",
                );
                ui.horizontal(|ui| {
                    for ext in ["mp4", "mov", "mkv", "mp3", "wav"] {
                        ui.selectable_value(&mut self.job.format, ext, ext.to_uppercase());
                    }
                });
                detail(
                    ui,
                    "Requires internet, yt-dlp and FFmpeg. Your local files stay on this device.",
                );
            }
        }
    }
    fn tool(&mut self, ui: &mut Ui, kind: Kind) {
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if kind != Kind::Download {
                self.selection(ui, kind);
                ui.separator();
            }
            self.options(ui, kind);
        });
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if ui.button("Output folder").clicked() {
                    self.dialog.pick_directory()
                }
                if self.job.folder.is_some() && ui.button("Reset").clicked() {
                    self.job.folder = None;
                }
                let name = self
                    .job
                    .folder
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| {
                        if kind == Kind::Download {
                            "Choose a folder".into()
                        } else {
                            "Next to the original".into()
                        }
                    });
                ui.add(Label::new(&name).truncate()).on_hover_text(name);
            });
            ui.horizontal(|ui| {
                let label = match kind {
                    Kind::Image if self.job.images_pdf => "Create PDF",
                    Kind::Image => "Export images",
                    Kind::Video => "Create GIF",
                    Kind::Download => "Download",
                    Kind::Pdf if self.job.pdf == Pdf::Merge => "Merge PDFs",
                    Kind::Pdf => "Export copy",
                };
                let ready = if kind == Kind::Download {
                    !self.job.link.trim().is_empty() && self.job.folder.is_some()
                } else {
                    !self.job.paths.is_empty()
                };
                ui.add_enabled_ui(ready, |ui| {
                    if primary(ui, label) {
                        self.start(ui.ctx(), kind)
                    }
                });
                detail(ui, "Existing files are never overwritten.");
            });
        });
    }

    pub fn render(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ctx, |ui| {
                if self.page == Page::Home {
                    self.launcher(ui);
                    return;
                }
                let margin = ((ui.available_width() - 820.) / 2.).max(22.);
                Frame::new()
                    .inner_margin(Margin::symmetric(margin.min(120.) as i8, 20))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(self.busy.is_none(), Button::new("Back"))
                                .on_hover_text("Esc")
                                .clicked()
                            {
                                self.go(Page::Home);
                            }
                            let title = match self.page {
                                Page::Tool(k) => crate::launcher::title(k),
                                Page::History => "History",
                                Page::Home => return,
                            };
                            ui.label(RichText::new(title).font(bold(23.)));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if self.page == Page::History
                                    && !self.history.is_empty()
                                    && ui
                                        .button("Clear list")
                                        .on_hover_text("Keep all exported files")
                                        .clicked()
                                {
                                    self.history.clear();
                                }
                            });
                        });
                        ui.add_space(4.);
                        ScrollArea::vertical().id_salt("tool").show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if self.busy.is_some() {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(format!("Working…  {} saved", self.progress));
                                });
                            }
                            if let Some((ok, msg)) = &self.message {
                                ui.horizontal_wrapped(|ui| {
                                    ui.colored_label(
                                        if *ok {
                                            C::from_rgb(81, 222, 188)
                                        } else {
                                            ERROR
                                        },
                                        msg,
                                    );
                                    if *ok
                                        && let Some(p) = self.history.first()
                                        && ui.button("Show folder").clicked()
                                        && let Some(dir) = p.parent()
                                    {
                                        let _ = open::that_detached(dir);
                                    }
                                });
                            }
                            ui.add_enabled_ui(self.busy.is_none(), |ui| match self.page {
                                Page::Tool(kind) => self.tool(ui, kind),
                                Page::History => self.recent(ui),
                                Page::Home => {}
                            });
                        });
                    });
            });
    }
}
