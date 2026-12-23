// Home is a single command palette. Tool pages retain the same processing state.
use super::*;
use crate::ui::{INK, MUTED, PURPLE, bold};
use Color32 as C;

struct Tool {
    kind: Kind,
    name: &'static str,
    description: &'static str,
    tags: &'static str,
    color: C,
}

const TOOLS: [Tool; 4] = [
    Tool {
        kind: Kind::Pdf,
        name: "PDF tools",
        description: "Merge, compress, rotate or extract pages and text",
        tags: "split organize documents",
        color: C::from_rgb(255, 115, 130),
    },
    Tool {
        kind: Kind::Image,
        name: "Image tools",
        description: "Resize, slice, rotate or convert images",
        tags: "photo png webp jpeg jpg bmp tiff images to pdf split compress",
        color: C::from_rgb(70, 215, 186),
    },
    Tool {
        kind: Kind::Video,
        name: "Video to GIF",
        description: "Trim a video into a looping GIF",
        tags: "clip ffmpeg movie mp4 mov avi mkv",
        color: C::from_rgb(183, 142, 255),
    },
    Tool {
        kind: Kind::Download,
        name: "Downloader",
        description: "Download video or audio from a link",
        tags: "youtube tiktok facebook pinterest mp3 wav save media url",
        color: C::from_rgb(99, 181, 255),
    },
];

pub fn title(k: Kind) -> &'static str {
    TOOLS.iter().find(|t| t.kind == k).unwrap().name
}

fn matches(query: &str) -> Vec<&'static Tool> {
    let q = query.trim().to_ascii_lowercase();
    TOOLS
        .iter()
        .filter(|tool| {
            if q.is_empty() {
                return true;
            }
            let terms =
                format!("{} {} {}", tool.name, tool.description, tool.tags).to_ascii_lowercase();
            q.split_whitespace()
                .all(|w| terms.split_whitespace().any(|term| term.starts_with(w)))
        })
        .collect()
}

fn glow(p: &Painter, center: Pos2, radii: Vec2, color: C) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for i in 0..48 {
        mesh.colored_vertex(
            center + Vec2::angled(std::f32::consts::TAU * i as f32 / 48.) * radii,
            C::TRANSPARENT,
        );
        mesh.add_triangle(0, i + 1, (i + 1) % 48 + 1);
    }
    p.add(mesh);
}

fn sky(p: &Painter, r: Rect, mid: Pos2) {
    glow(
        p,
        mid,
        vec2(490., 375.),
        C::from_rgba_unmultiplied(100, 64, 202, 72),
    );
    glow(
        p,
        mid,
        vec2(170., 125.),
        C::from_rgba_unmultiplied(119, 74, 246, 52),
    );
    // Small fixed constellation around the hood, away from interactive content.
    for (x, y, size) in [
        (-97., -27., 4.),
        (-135., 8., 1.),
        (-76., 21., 1.6),
        (-56., -48., 1.),
        (68., -34., 1.7),
        (95., 5., 5.),
        (131., -19., 1.),
        (73., 43., 1.),
    ] {
        let pos = mid + vec2(x, y);
        let c = C::from_rgb(165, 148, 236);
        if size < 2. {
            p.circle_filled(pos, size, c);
        } else {
            for dir in [Vec2::X, Vec2::Y] {
                p.line_segment(
                    [pos - dir * size, pos + dir * size],
                    Stroke::new(1.5_f32, c),
                );
            }
        }
    }
    for i in 1..68 {
        let pos = r.min
            + r.size()
                * vec2(
                    (i * 137 % 313) as f32 / 313.,
                    (i * i * 41 % 257) as f32 / 257.,
                );
        p.circle_filled(
            pos,
            if i % 4 == 0 { 1.1 } else { 0.7 },
            C::from_white_alpha(20 + (i * 47 % 59) as u8),
        );
    }
}

fn tile(p: &Painter, at: Pos2, tool: &Tool) {
    let c = tool.color;
    let center = |x, y| at + vec2(x, y);
    let box_at = |x, y, w, h| Rect::from_center_size(center(x, y), vec2(w, h));
    let ink = C::from_rgb(20, 20, 36);
    let stroke = Stroke::new(3.0_f32, ink);
    let lines = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| center(x, y)).collect(),
            stroke,
        ));
    };
    glow(p, at, vec2(53., 50.), c.gamma_multiply(0.16));
    match tool.kind {
        Kind::Pdf => {
            p.rect_filled(box_at(0., 6., 34., 30.), 6, c);
            p.rect_filled(
                box_at(-6.5, -8., 21., 26.),
                CornerRadius {
                    nw: 6,
                    ..Default::default()
                },
                c,
            );
            p.add(Shape::convex_polygon(
                vec![center(4., -21.), center(17., -8.), center(4., -8.)],
                C::from_rgb(255, 200, 211),
                Stroke::NONE,
            ));
            for (x, y, w) in [(0., 0., 18.), (-3., 7., 12.)] {
                p.rect_filled(box_at(x, y, w, 2.8), 2, ink);
            }
        }
        Kind::Image => {
            p.rect_filled(box_at(-3., -4., 37., 31.), 6, C::from_rgb(35, 135, 134));
            p.rect(
                box_at(3., 3., 38., 32.),
                6,
                c,
                Stroke::new(2.5_f32, ink),
                StrokeKind::Outside,
            );
            p.circle_filled(center(-6., -4.), 3.3, ink);
            lines(&[(-11., 12.), (-4., 5.), (0., 9.), (9., 0.), (18., 10.)]);
        }
        Kind::Video => {
            p.rect_filled(box_at(0., 0., 44., 35.), 9, c);
            p.add(Shape::convex_polygon(
                vec![center(-5., -9.), center(10., 0.), center(-5., 9.)],
                ink,
                Stroke::NONE,
            ));
        }
        Kind::Download => {
            p.rect_filled(box_at(0., 14., 41., 11.), 5, c);
            p.circle_filled(center(14., 14.), 1.6, ink);
            p.rect_filled(box_at(0., -10., 7., 23.), 3, c);
            p.add(Shape::convex_polygon(
                vec![center(-13., -7.), center(13., -7.), center(0., 6.)],
                c,
                Stroke::NONE,
            ));
        }
    }
}

impl App {
    pub fn launcher(&mut self, ui: &mut Ui) {
        let r = ui.max_rect();
        let width = (r.width() - 48.).min(584.);
        let center = r.center() + vec2(0., 10.);
        let brand = center - vec2(0., 137.);
        let p = ui.painter().clone();
        sky(&p, r, brand);
        p.image(
            self.wizard.id(),
            Rect::from_center_size(brand, Vec2::splat(104.)),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            C::WHITE,
        );
        p.text(
            brand + vec2(0., 82.),
            Align2::CENTER_CENTER,
            "WizLab",
            bold(34.),
            INK,
        );

        let history = Rect::from_min_size(r.right_top() + vec2(-124., 20.), vec2(102., 36.));
        let response = ui
            .interact(history, ui.id().with("history"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let color = if response.hovered() || response.has_focus() {
            INK
        } else {
            MUTED
        };
        if response.hovered() || response.has_focus() {
            p.rect_filled(history, 10, C::from_white_alpha(15));
        }
        crate::ui::clock(&p, history.left_center() + vec2(20., 0.), color);
        p.text(
            history.left_center() + vec2(38., 0.),
            Align2::LEFT_CENTER,
            "History",
            FontId::proportional(14.),
            color,
        );
        if response.clicked() {
            self.go(Page::History);
            return;
        }

        let bar = Rect::from_center_size(center + vec2(0., 23.), vec2(width, 64.));
        let id = ui.make_persistent_id("tool-query");
        // Typing from home goes straight into search. Leave dialog input alone.
        if !matches!(self.dialog.state(), egui_file_dialog::DialogState::Open)
            && (ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K))
                || ui.input(|i| {
                    i.events
                        .iter()
                        .any(|e| matches!(e, eframe::egui::Event::Text(t) if !t.trim().is_empty()))
                }))
        {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let focused = ui.memory(|m| m.has_focus(id));
        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        let border = if focused || hovering {
            C::from_rgb(160, 133, 255)
        } else {
            C::from_rgb(76, 74, 101)
        };
        p.rect(
            bar,
            17,
            C::from_rgb(34, 34, 51),
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let mag = bar.left_center() + vec2(29., -1.);
        let stroke = Stroke::new(2.0_f32, MUTED);
        p.circle_stroke(mag, 7.5, stroke);
        p.line_segment([mag + vec2(5., 5.), mag + vec2(11., 11.)], stroke);
        let button = Rect::from_center_size(bar.right_center() - vec2(75., 0.), vec2(130., 44.));
        let edit = Rect::from_min_max(
            bar.min + vec2(53., 10.),
            button.left_bottom() - vec2(10., 0.),
        );
        let input = ui.put(
            edit,
            TextEdit::singleline(&mut self.query)
                .id(id)
                .frame(false)
                .vertical_align(Align::Center)
                .font(FontId::proportional(16.))
                .hint_text(
                    RichText::new(if hovering {
                        "Drop to open"
                    } else {
                        "Search tools or drop files"
                    })
                    .color(MUTED),
                ),
        );

        if ui
            .put(
                button,
                Button::new(RichText::new("Open files").color(C::WHITE).font(bold(15.)))
                    .fill(PURPLE)
                    .corner_radius(11),
            )
            .on_hover_text(if cfg!(target_os = "macos") {
                "Cmd + O"
            } else {
                "Ctrl + O"
            })
            .clicked()
        {
            self.choose(false)
        }

        if input.changed() {
            self.message = None;
        }
        let tools = matches(&self.query);
        if !self.query.trim().is_empty()
            && input.lost_focus()
            && ui.input(|i| i.key_pressed(Key::Enter))
            && let Some(first) = tools.first()
        {
            self.go(Page::Tool(first.kind));
            return;
        }
        let y = bar.bottom() + 30.;
        if tools.is_empty() {
            p.text(
                pos2(center.x, y + 26.),
                Align2::CENTER_CENTER,
                "No tools found. Try PDF, image, GIF or download.",
                FontId::proportional(15.),
                MUTED,
            );
        }
        let step = width / 4.;
        for (i, tool) in tools.iter().enumerate() {
            let x = center.x + (i as f32 - (tools.len() as f32 - 1.) / 2.) * step;
            let rect = Rect::from_center_size(pos2(x, y + 53.), vec2(step - 8., 106.));
            let res = ui
                .interact(rect, ui.id().with(tool.name), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tool.description);
            let selected = res.hovered() || res.has_focus() || (!self.query.is_empty() && i == 0);
            if selected {
                p.rect_filled(rect, 15, C::from_white_alpha(15));
            }
            tile(&p, pos2(x, y + 37.), tool);
            p.text(
                pos2(x, y + 80.),
                Align2::CENTER_CENTER,
                tool.name,
                FontId::proportional(15.),
                INK,
            );
            if res.clicked() {
                self.go(Page::Tool(tool.kind));
                return;
            }
        }
        if let Some((_, message)) = &self.message {
            let error = Rect::from_center_size(pos2(center.x, y + 143.), vec2(width, 42.));
            ui.put(
                error,
                Label::new(RichText::new(message).color(crate::ui::ERROR)).truncate(),
            )
            .on_hover_text(message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Event as InputEvent;
    #[test]
    fn search_actions_and_formats() {
        let results = |q| matches(q).iter().map(|t| t.kind).collect::<Vec<_>>();
        assert_eq!(results("res"), [Kind::Image]);
        assert_eq!(results("PDF Merge"), [Kind::Pdf]);
        assert_eq!(results("gif"), [Kind::Video]);
        assert_eq!(results("mp3"), [Kind::Download]);
        assert!(results("spreadsheet").is_empty());
        assert_eq!(results("").len(), 4);
    }

    #[test]
    fn launcher_keyboard_and_compact_window() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(620., 520.));
        let frame = |app: &mut App, events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| app.frame(ctx),
            )
        };
        let key = |key| InputEvent::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let out = frame(&mut app, vec![]);
        // All four painted tool names must fit and remain independently clickable.
        let mut names = Vec::new();
        for s in out.shapes {
            if let Shape::Text(t) = s.shape
                && TOOLS.iter().any(|tool| tool.name == t.galley.text())
            {
                let rect = t.visual_bounding_rect();
                assert!(screen.contains_rect(rect));
                assert!(names.iter().all(|&old| !rect.intersects(old)));
                names.push(rect);
            }
        }
        assert_eq!(names.len(), 4);
        frame(&mut app, vec![InputEvent::Text("res".into())]);
        assert_eq!(app.query, "res");
        frame(&mut app, vec![key(Key::Enter)]);
        assert!(app.page == Page::Tool(Kind::Image));
        frame(&mut app, vec![key(Key::Escape)]);
        assert!(app.page == Page::Home);
        assert!(app.query.is_empty());
        frame(&mut app, vec![]);
        for (rect, tool) in names.iter().zip(&TOOLS) {
            let pos = rect.center();
            frame(&mut app, vec![InputEvent::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    &mut app,
                    vec![InputEvent::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            assert!(app.page == Page::Tool(tool.kind));
            app.go(Page::Home);
            frame(&mut app, vec![]);
        }
    }
}
