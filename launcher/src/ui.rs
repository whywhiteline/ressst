//! Інтерфейс: власна рамка вікна, три вкладки, анімований зимовий фон.
use crate::{game, skin};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Rounding, Sense, Stroke,
};
use std::{path::PathBuf, sync::mpsc};

const OPEN_TIME: f64 = 0.45;
const CLOSE_TIME: f64 = 0.3;
const ACCENT: Color32 = Color32::from_rgb(92, 196, 255);
const VIOLET: Color32 = Color32::from_rgb(150, 112, 255);
const TEXT: Color32 = Color32::from_rgb(236, 244, 255);
const MUTED: Color32 = Color32::from_rgb(134, 152, 184);
const GOOD: Color32 = Color32::from_rgb(94, 230, 168);
const WARN: Color32 = Color32::from_rgb(255, 190, 92);
const BAD: Color32 = Color32::from_rgb(255, 122, 134);

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Home,
    Skin,
    Settings,
}

enum PlayEvent {
    Status(String),
    Finished(Result<(), String>),
}

pub struct App {
    cfg: game::Config,
    skin: skin::Skin,
    tex: Option<egui::TextureHandle>,
    tab: Tab,
    yaw: f32,
    spin: bool,
    status: (String, Color32),
    loading: Option<mpsc::Receiver<Result<skin::Skin, String>>>,
    forge: Option<String>,
    installed: bool,
    minimize: bool,
    /// Час старту анімацій відкриття та закриття.
    opened: Option<f64>,
    closing: Option<f64>,
    tab_since: f64,
    boosting: Option<mpsc::Receiver<Result<String, String>>>,
    launching: Option<mpsc::Receiver<PlayEvent>>,
}

fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}
fn heavy(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heavy".into()))
}
fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn setup_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let files: [(&str, &[u8]); 3] = [
        ("regular", include_bytes!("../assets/Montserrat-Regular.ttf")),
        ("semi", include_bytes!("../assets/Montserrat-SemiBold.ttf")),
        ("heavy", include_bytes!("../assets/Montserrat-ExtraBold.ttf")),
    ];
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, bytes) in files {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(bytes));
        let mut chain = vec![name.to_string()];
        chain.extend(fallback.clone());
        let family = if name == "regular" { FontFamily::Proportional } else { FontFamily::Name(name.into()) };
        fonts.families.insert(family, chain);
    }
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.extreme_bg_color = Color32::from_rgb(9, 14, 28);
    v.selection.bg_fill = Color32::from_rgb(38, 96, 168);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    ctx.set_visuals(v);
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        setup_style(&cc.egui_ctx);
        let mut cfg = game::load_config();
        if cfg.dir.is_empty() {
            cfg.dir = game::default_dir().to_string_lossy().into_owned();
        }
        let dir = PathBuf::from(&cfg.dir);
        if cfg.nick.is_empty() {
            cfg.nick = game::detect_nick(&dir).unwrap_or_default();
        }
        let saved = game::load_saved_skin(&game::instance_dir(&dir));
        let fetch = saved.is_none() && !cfg.nick.is_empty();
        let mut app = App {
            cfg,
            skin: saved.unwrap_or_else(skin::default_skin),
            tex: None,
            tab: Tab::Home,
            yaw: 0.45,
            spin: false,
            status: ("Готовий до гри".into(), MUTED),
            loading: None,
            forge: None,
            installed: false,
            minimize: false,
            opened: None,
            closing: None,
            tab_since: 0.0,
            boosting: None,
            launching: None,
        };
        app.rescan();
        if fetch {
            app.fetch(&cc.egui_ctx);
        }
        app
    }

    fn rescan(&mut self) {
        let dir = PathBuf::from(&self.cfg.dir);
        self.forge = game::find_forge(&dir);
        self.installed = game::mod_installed(&dir);
    }

    fn fetch(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let (nick, ctx) = (self.cfg.nick.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(skin::fetch_by_name(&nick));
            ctx.request_repaint();
        });
        self.loading = Some(rx);
        self.status = ("Шукаю твій скін…".into(), MUTED);
    }

    fn set_skin(&mut self, s: skin::Skin) {
        self.skin = s;
        self.tex = None;
        self.save_skin();
    }

    fn save_skin(&mut self) {
        game::save_config(&self.cfg);
        let dir = game::instance_dir(&PathBuf::from(&self.cfg.dir));
        self.status = match game::save_skin(&dir, &self.skin) {
            Ok(()) => ("Скін збережено".into(), GOOD),
            Err(e) => (e, BAD),
        };
    }

    fn open_file(&mut self, path: PathBuf) {
        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| skin::from_bytes(&b, self.skin.slim)) {
            Ok(s) => self.set_skin(s),
            Err(e) => self.status = (e, BAD),
        }
    }

    /// Підготовка, Microsoft-вхід і прямий запуск Minecraft у фоновому потоці.
    fn play(&mut self, ctx: &egui::Context) {
        if self.launching.is_some() {
            return;
        }
        game::save_config(&self.cfg);
        let dir = PathBuf::from(&self.cfg.dir);
        if let Err(e) = game::save_skin(&game::instance_dir(&dir), &self.skin) {
            self.status = (e, BAD);
            return;
        }

        let (tx, rx) = mpsc::channel();
        let status_tx = tx.clone();
        let status_ctx = ctx.clone();
        let done_ctx = ctx.clone();
        let ram = self.cfg.ram;
        std::thread::spawn(move || {
            let result = crate::launch::launch_game(&dir, ram, move |message| {
                let _ = status_tx.send(PlayEvent::Status(message));
                status_ctx.request_repaint();
            });
            let _ = tx.send(PlayEvent::Finished(result));
            done_ctx.request_repaint();
        });
        self.launching = Some(rx);
        self.status = ("Запускаю Frost Client…".into(), MUTED);
    }
}

// ───────────────────────── малювання ─────────────────────────

fn quad(p: &Painter, pts: [Pos2; 4], colors: [Color32; 4]) {
    let mut m = egui::Mesh::default();
    for (pt, c) in pts.into_iter().zip(colors) {
        m.colored_vertex(pt, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Небо, полярне сяйво, гори та сніг.
fn scenery(p: &Painter, r: Rect, t: f32) {
    let top = Color32::from_rgb(7, 10, 24);
    let bottom = Color32::from_rgb(24, 48, 92);
    quad(p, [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], [top, top, bottom, bottom]);

    for i in 0..70u32 {
        let h = i.wrapping_mul(2_246_822_519);
        let pos = pos2(r.left() + (h % 997) as f32 / 997.0 * r.width(), r.top() + ((h >> 11) % 613) as f32 / 613.0 * r.height() * 0.55);
        let blink = 0.5 + 0.5 * (t * 1.3 + i as f32).sin();
        p.circle_filled(pos, 0.8, Color32::from_white_alpha((30.0 + 90.0 * blink) as u8));
    }

    // сяйво: смуги з м'якими краями, що повільно хвилюються
    for (k, color) in [Color32::from_rgb(52, 230, 190), ACCENT, VIOLET].into_iter().enumerate() {
        let k = k as f32;
        let n = 60;
        let at = |i: i32| {
            let u = i as f32 / n as f32;
            let x = r.left() + u * r.width();
            let y = r.top() + r.height() * (0.20 + k * 0.07)
                + (u * 6.0 + t * 0.35 + k * 2.0).sin() * 30.0
                + (u * 13.0 - t * 0.22 + k).sin() * 12.0;
            let a = (38.0 * (0.55 + 0.45 * (u * 9.0 + t * 0.5 + k * 1.7).sin())) as u8;
            (x, y, alpha(color, a))
        };
        for i in 0..n {
            let (x0, y0, c0) = at(i);
            let (x1, y1, c1) = at(i + 1);
            let clear = Color32::TRANSPARENT;
            quad(p, [pos2(x0, y0 - 80.0), pos2(x1, y1 - 80.0), pos2(x1, y1), pos2(x0, y0)], [clear, clear, c1, c0]);
            quad(p, [pos2(x0, y0), pos2(x1, y1), pos2(x1, y1 + 18.0), pos2(x0, y0 + 18.0)], [c0, c1, clear, clear]);
        }
    }

    // два шари "блокових" гір
    for (layer, color, base, amp) in [
        (0u32, Color32::from_rgb(44, 72, 124), 0.70, 120.0),
        (1u32, Color32::from_rgb(14, 25, 52), 0.82, 80.0),
    ] {
        let step = 16.0;
        let mut x = 0.0;
        while x < r.width() {
            let u = x / r.width();
            let wave = (u * 7.0 + layer as f32 * 2.3).sin() * 0.55 + (u * 17.0 + layer as f32).sin() * 0.25;
            let y = r.top() + r.height() * base - ((wave + 0.8).max(0.0) * amp * 0.6 / 8.0).floor() * 8.0;
            let cell = Rect::from_min_max(pos2(r.left() + x, y), pos2((r.left() + x + step).min(r.right()), r.bottom()));
            p.rect_filled(cell, 0.0, color);
            p.rect_filled(Rect::from_min_size(cell.min, vec2(cell.width(), 4.0)), 0.0, Color32::from_rgba_unmultiplied(190, 225, 255, 110));
            x += step;
        }
    }

    for i in 0..110u32 {
        let h = i.wrapping_mul(2_654_435_761);
        let depth = (h >> 8 & 3) as f32;
        let x = (h % 1000) as f32 / 1000.0 * r.width() + (t * 0.6 + i as f32).sin() * 14.0;
        let y = ((h >> 10) % 1000) as f32 / 1000.0 * r.height() + t * (16.0 + depth * 14.0);
        let pos = pos2(r.left() + x.rem_euclid(r.width()), r.top() + y % r.height());
        p.circle_filled(pos, 0.7 + depth * 0.55, Color32::from_white_alpha(40 + depth as u8 * 35));
    }
}

fn panel(p: &Painter, r: Rect) {
    p.rect_filled(r.translate(vec2(0.0, 6.0)).expand(2.0), 22.0, Color32::from_black_alpha(45));
    p.rect_filled(r, 20.0, Color32::from_rgba_unmultiplied(16, 28, 58, 188));
    // м'який блик зверху
    for i in 0..4 {
        let strip = Rect::from_min_max(r.min + vec2(1.0, 1.0), pos2(r.right() - 1.0, r.top() + 14.0 + i as f32 * 8.0));
        p.rect_filled(strip, Rounding { nw: 19.0, ne: 19.0, sw: 8.0, se: 8.0 }, Color32::from_white_alpha(2));
    }
    p.rect_stroke(r, 20.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(170, 210, 255, 55)));
    // відблиск біжить по верхньому краю
    let t = p.ctx().input(|i| i.time) as f32;
    let x = r.left() + 20.0 + (t * 0.18).fract() * (r.width() - 100.0);
    p.line_segment([pos2(x, r.top() + 0.5), pos2(x + 60.0, r.top() + 0.5)], Stroke::new(1.5_f32, Color32::from_white_alpha(130)));
}

/// "Рідкі" краплі, що повільно міняють форму.
fn liquid(p: &Painter, r: Rect, t: f32) {
    for (k, color) in [(0.0f32, ACCENT), (1.0, VIOLET), (2.0, Color32::from_rgb(60, 220, 200))] {
        let c = r.center()
            + vec2((t * 0.21 + k * 2.1).cos() * r.width() * 0.33, (t * 0.17 + k * 1.7).sin() * r.height() * 0.3);
        for layer in 0..14 {
            let size = 118.0 - layer as f32 * 7.0;
            let points = (0..48)
                .map(|i| {
                    let an = i as f32 / 48.0 * std::f32::consts::TAU;
                    let wobble = 1.0 + 0.05 * (an * 2.0 + t * 1.1 + k).sin() + 0.025 * (an * 3.0 - t * 0.8).sin();
                    c + vec2(an.cos(), an.sin()) * size * wobble
                })
                .collect();
            p.add(egui::Shape::convex_polygon(points, color.gamma_multiply(0.012), Stroke::NONE));
        }
    }
}

/// Кнопка з плавним підсвічуванням.
fn button(ui: &mut egui::Ui, r: Rect, label: &str, primary: bool) -> bool {
    let resp = ui.interact(r, ui.id().with(label), Sense::click());
    let h = ui.ctx().animate_bool(resp.id, resp.hovered());
    let fill = if primary {
        mix(Color32::from_rgb(36, 112, 214), Color32::from_rgb(58, 146, 246), h)
    } else {
        mix(Color32::from_rgb(26, 39, 70), Color32::from_rgb(42, 64, 108), h)
    };
    let p = ui.painter();
    p.rect_filled(r, 11.0, fill);
    p.rect_stroke(r, 11.0, Stroke::new(1.0_f32, alpha(ACCENT, (30.0 + 150.0 * h) as u8)));
    p.text(r.center(), Align2::CENTER_CENTER, label, semi(14.0), TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn play_button(ui: &mut egui::Ui, r: Rect, t: f32) -> bool {
    let resp = ui.interact(r, ui.id().with("play"), Sense::click());
    let h = ui.ctx().animate_bool(resp.id, resp.hovered());
    let r = r.expand(h * 2.0);
    let p = ui.painter();
    let pulse = 0.5 + 0.5 * (t * 2.0).sin();
    for i in 1..10 {
        let a = (16.0 + 14.0 * h + 6.0 * pulse) * (1.0 - i as f32 / 10.0);
        p.rect_filled(r.expand(i as f32 * 2.4), 18.0 + i as f32 * 2.0, alpha(ACCENT, a as u8));
    }
    // суцільна основа дає заокруглені краї, градієнт лягає між ними
    let left = mix(Color32::from_rgb(34, 150, 232), Color32::from_rgb(52, 180, 255), h);
    let right = mix(Color32::from_rgb(112, 82, 232), Color32::from_rgb(140, 108, 255), h);
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.left() + 36.0, r.bottom())), Rounding { nw: 18.0, sw: 18.0, ne: 0.0, se: 0.0 }, left);
    p.rect_filled(Rect::from_min_max(pos2(r.right() - 36.0, r.top()), r.max), Rounding { ne: 18.0, se: 18.0, nw: 0.0, sw: 0.0 }, right);
    let (a, b) = (r.left() + 36.0, r.right() - 36.0);
    quad(p, [pos2(a, r.top()), pos2(b, r.top()), pos2(b, r.bottom()), pos2(a, r.bottom())], [left, right, right, left]);
    // значок «play» і напис
    let c = pos2(r.center().x - 62.0, r.center().y);
    p.add(egui::Shape::convex_polygon(vec![c + vec2(-7.0, -11.0), c + vec2(12.0, 0.0), c + vec2(-7.0, 11.0)], Color32::WHITE, Stroke::NONE));
    p.text(r.center() + vec2(16.0, 0.0), Align2::CENTER_CENTER, "ГРАТИ", heavy(28.0), Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Голова зі скіна (обличчя + верхній шар) як аватар.
fn avatar(p: &Painter, tex: &egui::TextureHandle, r: Rect) {
    for (u, grow) in [(8.0, 0.0), (40.0, 2.0)] {
        let uv = Rect::from_min_size(pos2(u / 64.0, 8.0 / 64.0), vec2(8.0 / 64.0, 8.0 / 64.0));
        p.image(tex.id(), r.expand(grow), uv, Color32::WHITE);
    }
}

fn chip(p: &Painter, pos: Pos2, label: &str, color: Color32) -> f32 {
    let galley = p.layout_no_wrap(label.to_string(), semi(12.0), TEXT);
    let r = Rect::from_min_size(pos, vec2(galley.size().x + 34.0, 28.0));
    p.rect_filled(r, 14.0, Color32::from_rgba_unmultiplied(8, 14, 30, 200));
    p.circle_filled(pos2(r.left() + 14.0, r.center().y), 4.0, color);
    p.galley(pos2(r.left() + 24.0, r.center().y - galley.size().y / 2.0), galley, TEXT);
    r.width()
}

impl App {
    fn titlebar(&mut self, ui: &mut egui::Ui, full: Rect) {
        let bar = Rect::from_min_size(full.min, vec2(full.width(), 40.0));
        let drag = ui.interact(bar, ui.id().with("drag"), Sense::drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        for (i, close) in [(0.0, true), (1.0, false)] {
            let r = Rect::from_min_size(pos2(full.right() - 40.0 - i * 36.0, full.top() + 8.0), vec2(30.0, 26.0));
            let resp = ui.interact(r, ui.id().with(("win", close)), Sense::click());
            let p = ui.painter();
            if resp.hovered() {
                p.rect_filled(r, 8.0, if close { Color32::from_rgb(214, 62, 80) } else { Color32::from_white_alpha(28) });
            }
            let c = r.center();
            let s = Stroke::new(1.6_f32, TEXT);
            if close {
                p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
                p.line_segment([c + vec2(5.0, -5.0), c + vec2(-5.0, 5.0)], s);
            } else {
                p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s);
            }
            if resp.clicked() {
                if close {
                    self.closing = Some(ui.input(|i| i.time));
                } else {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, side: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(side, Rounding { nw: 16.0, sw: 16.0, ne: 0.0, se: 0.0 }, Color32::from_rgb(8, 12, 26));
        p.text(side.min + vec2(26.0, 28.0), Align2::LEFT_TOP, "FROST", heavy(28.0), ACCENT);
        p.text(side.min + vec2(27.0, 61.0), Align2::LEFT_TOP, "C L I E N T", semi(11.0), MUTED);
        let target = side.top() + 116.0 + self.tab as usize as f32 * 50.0;
        let fast = ui.ctx().animate_value_with_time(ui.id().with("blob-fast"), target, 0.16);
        let slow = ui.ctx().animate_value_with_time(ui.id().with("blob-slow"), target, 0.34);
        let pill = Rect::from_min_max(
            pos2(side.left() + 14.0, fast.min(slow)),
            pos2(side.right() - 14.0, fast.max(slow) + 42.0),
        );
        p.rect_filled(pill.expand(2.0), 15.0, ACCENT.gamma_multiply(0.05));
        p.rect_filled(pill, 13.0, ACCENT.gamma_multiply(0.14));
        p.rect_stroke(pill, 13.0, Stroke::new(1.0_f32, alpha(ACCENT, 90)));
        p.line_segment([pill.left_top() + vec2(14.0, 1.0), pill.right_top() + vec2(-14.0, 1.0)], Stroke::new(1.0_f32, Color32::from_white_alpha(80)));
        for (i, (tab, label)) in [(Tab::Home, "Головна"), (Tab::Skin, "Скін"), (Tab::Settings, "Налаштування")].into_iter().enumerate() {
            let r = Rect::from_min_size(side.min + vec2(14.0, 116.0 + i as f32 * 50.0), vec2(side.width() - 28.0, 42.0));
            let resp = ui.interact(r, ui.id().with(label), Sense::click());
            let active = self.tab == tab;
            let h = ui.ctx().animate_bool(resp.id, active || resp.hovered());
            if !active {
                p.rect_filled(r, 13.0, alpha(ACCENT, (h * 16.0) as u8));
            }
            p.text(r.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, label, semi(14.0), mix(MUTED, TEXT, h));
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.tab = tab;
                self.tab_since = ui.input(|i| i.time);
                self.rescan();
            }
        }
        p.text(side.left_bottom() + vec2(26.0, -22.0), Align2::LEFT_BOTTOM, "1.20.1 · Forge", regular(12.0), MUTED);
    }

    fn model(&mut self, ui: &mut egui::Ui, tex: &egui::TextureHandle, area: Rect, scale: f32, t: f32) {
        let drag = ui.interact(area, ui.id().with("model"), Sense::drag());
        if drag.dragged() {
            self.yaw += drag.drag_delta().x * 0.012;
            self.spin = false;
        } else if self.spin {
            self.yaw += ui.input(|i| i.stable_dt).min(0.05) * 0.6;
        }
        // на головній модель лише злегка погойдується
        let yaw = if self.spin { self.yaw } else { self.yaw + (t * 0.7).sin() * 0.12 };
        let bob = vec2(0.0, (t * 1.4).sin() * 3.0);
        skin::draw(ui.painter(), tex, area.center() + bob, scale, yaw, self.skin.slim, t);
    }

    fn home(&mut self, ui: &mut egui::Ui, tex: &egui::TextureHandle, r: Rect, t: f32) {
        let p = ui.painter().clone();
        let o = r.min;
        p.text(o + vec2(40.0, 72.0), Align2::LEFT_TOP, "Зимовий сезон", semi(14.0), ACCENT);
        p.text(o + vec2(38.0, 96.0), Align2::LEFT_TOP, "Готовий\nдо гри?", heavy(46.0), TEXT);

        let card = Rect::from_min_size(o + vec2(40.0, 232.0), vec2(270.0, 72.0));
        panel(&p, card);
        avatar(&p, tex, Rect::from_min_size(card.min + vec2(16.0, 14.0), vec2(44.0, 44.0)));
        let nick = if self.cfg.nick.is_empty() { "Без ніка" } else { &self.cfg.nick };
        p.text(card.min + vec2(76.0, 18.0), Align2::LEFT_TOP, nick, semi(17.0), TEXT);
        p.text(card.min + vec2(76.0, 43.0), Align2::LEFT_TOP, "Натисни, щоб змінити скін", regular(11.0), MUTED);
        if ui.interact(card, ui.id().with("card"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.tab = Tab::Skin;
            self.tab_since = ui.input(|i| i.time);
        }

        let mut x = o.x + 40.0;
        for (ok, label) in [
            (self.forge.is_some(), if self.forge.is_some() { "Forge 1.20.1" } else { "Forge не знайдено" }),
            (self.installed, if self.installed { "Мод встановлено" } else { "Мод ще не стоїть" }),
        ] {
            x += chip(&p, pos2(x, o.y + 320.0), label, if ok { GOOD } else { WARN }) + 8.0;
        }

        let area = Rect::from_min_size(pos2(r.right() - 320.0, o.y + 60.0), vec2(280.0, 400.0));
        self.model(ui, tex, area, 9.6, t);

        if self.launching.is_none()
            && play_button(ui, Rect::from_min_size(o + vec2(40.0, 468.0), vec2(300.0, 70.0)), t)
        {
            self.play(ui.ctx());
        }
        let galley = p.layout(self.status.0.clone(), semi(13.0), self.status.1, r.width() - 400.0);
        p.galley(pos2(o.x + 366.0, o.y + 503.0 - galley.size().y / 2.0), galley, self.status.1);
    }

    fn skin_tab(&mut self, ui: &mut egui::Ui, tex: &egui::TextureHandle, r: Rect, t: f32) {
        let p = ui.painter().clone();
        let left = Rect::from_min_size(r.min + vec2(32.0, 56.0), vec2(300.0, 510.0));
        panel(&p, left);
        self.model(ui, tex, left.shrink2(vec2(10.0, 30.0)), 11.5, t);
        p.text(left.center_bottom() - vec2(0.0, 22.0), Align2::CENTER_CENTER, "Крути мишкою", regular(12.0), MUTED);

        let right = Rect::from_min_size(r.min + vec2(352.0, 56.0), vec2(r.width() - 384.0, 510.0));
        panel(&p, right);
        let o = right.min + vec2(28.0, 28.0);
        let w = right.width() - 56.0;
        p.text(o, Align2::LEFT_TOP, "Твій скін", heavy(24.0), TEXT);
        p.text(o + vec2(0.0, 48.0), Align2::LEFT_TOP, "Нік у Minecraft", semi(12.0), MUTED);
        ui.put(
            Rect::from_min_size(o + vec2(0.0, 70.0), vec2(w, 40.0)),
            egui::TextEdit::singleline(&mut self.cfg.nick).font(semi(16.0)).margin(vec2(12.0, 10.0)),
        );
        let label = if self.loading.is_some() { "Завантажую…" } else { "Підтягнути мій скін" };
        if button(ui, Rect::from_min_size(o + vec2(0.0, 122.0), vec2(w, 42.0)), label, true) && self.loading.is_none() {
            self.fetch(ui.ctx());
        }
        if button(ui, Rect::from_min_size(o + vec2(0.0, 174.0), vec2(w, 42.0)), "Вибрати PNG з компʼютера", false) {
            #[cfg(windows)]
            if let Some(f) = rfd::FileDialog::new().add_filter("Скін", &["png"]).pick_file() {
                self.open_file(f);
            }
        }
        let slim_label = if self.skin.slim { "Руки: тонкі (Alex)" } else { "Руки: звичайні (Steve)" };
        if button(ui, Rect::from_min_size(o + vec2(0.0, 226.0), vec2(w, 42.0)), slim_label, false) {
            self.skin.slim = !self.skin.slim;
            self.save_skin();
        }
        p.text(o + vec2(0.0, 290.0), Align2::LEFT_TOP, "Можна просто перетягнути PNG у вікно.\nЦей скін у грі бачиш тільки ти.", regular(12.0), MUTED);
        ui.put(
            Rect::from_min_size(o + vec2(0.0, 342.0), vec2(w, 24.0)),
            egui::Hyperlink::from_label_and_url("Змінити скін для всіх на minecraft.net", "https://www.minecraft.net/msaprofile/mygames/editskin"),
        );
        let galley = p.layout(self.status.0.clone(), semi(13.0), self.status.1, w);
        p.galley(o + vec2(0.0, 400.0), galley, self.status.1);
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui, r: Rect) {
        let p = ui.painter().clone();
        let card = Rect::from_min_size(r.min + vec2(32.0, 56.0), vec2(r.width() - 64.0, 510.0));
        panel(&p, card);
        let o = card.min + vec2(28.0, 28.0);
        let w = card.width() - 56.0;
        p.text(o, Align2::LEFT_TOP, "Налаштування", heavy(24.0), TEXT);

        p.text(o + vec2(0.0, 52.0), Align2::LEFT_TOP, "Папка .minecraft", semi(12.0), MUTED);
        let edit = ui.put(
            Rect::from_min_size(o + vec2(0.0, 74.0), vec2(w, 38.0)),
            egui::TextEdit::singleline(&mut self.cfg.dir).margin(vec2(12.0, 10.0)),
        );
        if edit.changed() {
            self.rescan();
        }
        let (text, color) = match &self.forge {
            Some(name) => (format!("Знайдено версію «{name}»"), GOOD),
            None => ("Forge 1.20.1 тут не знайдено".to_string(), WARN),
        };
        p.text(o + vec2(0.0, 122.0), Align2::LEFT_TOP, text, semi(12.0), color);

        p.text(o + vec2(0.0, 168.0), Align2::LEFT_TOP, "Вхід у Microsoft", semi(12.0), MUTED);
        p.text(
            o + vec2(0.0, 190.0),
            Align2::LEFT_TOP,
            "Перший запуск відкриє офіційну сторінку Microsoft.",
            regular(12.0),
            TEXT,
        );
        p.text(
            o + vec2(0.0, 214.0),
            Align2::LEFT_TOP,
            "Пароль вводиться тільки на сайті Microsoft.",
            regular(12.0),
            MUTED,
        );
        p.text(
            o + vec2(0.0, 238.0),
            Align2::LEFT_TOP,
            "Надалі збережена сесія оновлюватиметься автоматично.",
            regular(12.0),
            MUTED,
        );
        p.text(o + vec2(0.0, 306.0), Align2::LEFT_TOP, "Памʼять для Minecraft", semi(12.0), MUTED);
        let slider = ui.put(
            Rect::from_min_size(o + vec2(0.0, 328.0), vec2(360.0, 24.0)),
            egui::Slider::new(&mut self.cfg.ram, 2..=16).suffix(" ГБ"),
        );
        if slider.changed() {
            game::save_config(&self.cfg);
        }
        p.text(o + vec2(0.0, 362.0), Align2::LEFT_TOP, "Моди швидкодії (Embeddium та інші) дають набагато більше FPS", semi(12.0), MUTED);
        let label = if self.boosting.is_some() { "Качаю…" } else { "Встановити моди на FPS" };
        if button(ui, Rect::from_min_size(o + vec2(0.0, 384.0), vec2(260.0, 40.0)), label, true) && self.boosting.is_none() {
            let (tx, rx) = mpsc::channel();
            let (dir, ctx) = (PathBuf::from(&self.cfg.dir), ui.ctx().clone());
            std::thread::spawn(move || {
                let _ = tx.send(crate::boost::install(&game::instance_dir(&dir)));
                ctx.request_repaint();
            });
            self.boosting = Some(rx);
            self.status = ("Качаю моди з Modrinth…".into(), MUTED);
        }
        let galley = p.layout(self.status.0.clone(), semi(12.0), self.status.1, w - 280.0);
        p.galley(o + vec2(276.0, 396.0), galley, self.status.1);
        p.text(o + vec2(0.0, 440.0), Align2::LEFT_TOP, "У грі: Insert — меню, R — KillAura, C — зум", regular(12.0), MUTED);
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(result) = self.loading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.loading = None;
            match result {
                Ok(s) => self.set_skin(s),
                Err(e) => self.status = (e, BAD),
            }
        }
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            self.open_file(path);
        }
        let tex = self
            .tex
            .get_or_insert_with(|| {
                let img = egui::ColorImage::from_rgba_unmultiplied([64, 64], self.skin.img.as_raw());
                ctx.load_texture("skin", img, egui::TextureOptions::NEAREST)
            })
            .clone();
        let t = ctx.input(|i| i.time) as f32;
        if let Some(result) = self.boosting.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.boosting = None;
            self.status = match result {
                Ok(msg) => (msg, GOOD),
                Err(e) => (e, BAD),
            };
        }

        let mut launch_finished = None;
        if let Some(rx) = self.launching.as_ref() {
            while let Ok(event) = rx.try_recv() {
                match event {
                    PlayEvent::Status(message) => {
                        if message == "Minecraft запущено" {
                            self.minimize = true;
                        }
                        self.status = (message, MUTED);
                    }
                    PlayEvent::Finished(result) => launch_finished = Some(result),
                }
            }
        }
        if let Some(result) = launch_finished {
            self.launching = None;
            self.rescan();
            match result {
                Ok(()) => self.status = ("Minecraft закрито".into(), GOOD),
                Err(error) => {
                    self.status = (error, BAD);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                }
            }
        }

        if std::mem::take(&mut self.minimize) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }

        // анімації: вікно виростає і проявляється, при закритті стискається і тане
        let now = ctx.input(|i| i.time);
        let opened = *self.opened.get_or_insert(now);
        if ctx.input(|i| i.viewport().close_requested()) {
            let done = self.closing.is_some_and(|c| now - c >= CLOSE_TIME);
            if !done {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.closing.get_or_insert(now);
            }
        }
        let appear = (((now - opened) / OPEN_TIME) as f32).clamp(0.0, 1.0);
        let leave = self.closing.map_or(0.0, |c| (((now - c) / CLOSE_TIME) as f32).clamp(0.0, 1.0));
        let shown = (1.0 - (1.0 - appear).powi(3)) * (1.0 - leave * leave);
        if leave >= 1.0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let full = ui.max_rect();
            ui.set_opacity(shown);
            let scale = 0.88 + 0.12 * shown;
            let shift = full.center().to_vec2() * (1.0 - scale) + vec2(0.0, 24.0 * (1.0 - shown));
            ctx.set_transform_layer(ui.layer_id(), egui::emath::TSTransform::new(shift, scale));
            let side = Rect::from_min_size(full.min, vec2(200.0, full.height()));
            let main = Rect::from_min_max(pos2(side.right(), full.top()), full.max);
            scenery(&ui.painter().with_clip_rect(main), main, t);
            liquid(&ui.painter().with_clip_rect(main), main, t);
            self.sidebar(ui, side);
            self.titlebar(ui, full);
            let k = (((now - self.tab_since) / 0.4) as f32).clamp(0.0, 1.0);
            let k = 1.0 - (1.0 - k).powi(3);
            let page = main.translate(vec2(0.0, (1.0 - k) * 26.0));
            let before = shown;
            ui.set_opacity(before * k);
            match self.tab {
                Tab::Home => self.home(ui, &tex, page, t),
                Tab::Skin => self.skin_tab(ui, &tex, page, t),
                Tab::Settings => self.settings_tab(ui, page),
            }
            ui.set_opacity(before);
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}
