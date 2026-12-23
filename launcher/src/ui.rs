//! Frost Client desktop launcher UI.
use crate::{game, skin};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Rounding, Sense, Stroke,
};
use std::{path::PathBuf, sync::mpsc};

const OPEN_TIME: f64 = 0.45;
const CLOSE_TIME: f64 = 0.3;
const ACCENT: Color32 = Color32::from_rgb(255, 174, 112);
const TEXT: Color32 = Color32::from_rgb(236, 244, 255);
const MUTED: Color32 = Color32::from_rgb(190, 171, 165);
const GOOD: Color32 = Color32::from_rgb(120, 220, 170);
const WARN: Color32 = Color32::from_rgb(255, 195, 112);
const BAD: Color32 = Color32::from_rgb(255, 118, 126);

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
    v.extreme_bg_color = Color32::from_rgb(24, 15, 32);
    v.selection.bg_fill = Color32::from_rgb(133, 75, 72);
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
            status: ("Ready to play".into(), MUTED),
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
        self.status = ("Looking up your skin...".into(), MUTED);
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
            Ok(()) => ("Skin saved".into(), GOOD),
            Err(e) => (e, BAD),
        };
    }

    fn open_file(&mut self, path: PathBuf) {
        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| skin::from_bytes(&b, self.skin.slim)) {
            Ok(s) => self.set_skin(s),
            Err(e) => self.status = (e, BAD),
        }
    }

    /// Install the client, shader support and open the selected Minecraft launcher.
    fn play(&mut self, ctx: &egui::Context) {
        if self.launching.is_some() { return; }
        game::save_config(&self.cfg);
        let dir = PathBuf::from(&self.cfg.dir);
        let launcher = self.cfg.launcher.clone();
        let ram = self.cfg.ram;
        let player_skin = skin::Skin { img: self.skin.img.clone(), slim: self.skin.slim };

        let (tx, rx) = mpsc::channel();
        let status_tx = tx.clone();
        let status_ctx = ctx.clone();
        let done_ctx = ctx.clone();
        std::thread::spawn(move || {
            let notify = |message: &str| {
                let _ = status_tx.send(PlayEvent::Status(message.to_owned()));
                status_ctx.request_repaint();
            };
            let result = (|| {
                if game::find_forge(&dir).is_none() {
                    return Err("Forge 1.20.1 was not found. Install it in the selected game folder first.".to_owned());
                }
                notify("Installing Frost Client...");
                let instance = game::instance_dir(&dir);
                game::install_mod(&dir)?;
                game::save_skin(&instance, &player_skin)?;
                notify("Installing Oculus and E-LITE shaders...");
                let shader_message = crate::shaders::install(&instance)?;
                notify(&shader_message);
                if launcher.is_empty() {
                    notify("Preparing the Frost Client profile...");
                    if !game::write_profile(&dir, ram)? {
                        return Err("Could not create the Frost Client profile in the official launcher.".into());
                    }
                }
                notify("Opening your Minecraft launcher...");
                game::open_game_launcher(&launcher)?;
                Ok(())
            })();
            let _ = tx.send(PlayEvent::Finished(result));
            done_ctx.request_repaint();
        });
        self.launching = Some(rx);
        self.status = ("Preparing Frost Client...".into(), MUTED);
    }
}

// ───────────────────────── rendering ─────────────────────────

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
    // Restrained winter dusk: a warm sun, quiet ridgelines and light snowfall.
    let top = Color32::from_rgb(27, 27, 47);
    let middle = Color32::from_rgb(111, 65, 80);
    let horizon = Color32::from_rgb(205, 120, 91);
    let lower = Color32::from_rgb(53, 39, 53);
    let bands = 32;
    for i in 0..bands {
        let u = i as f32 / (bands - 1) as f32;
        let color = if u < 0.58 {
            mix(top, middle, u / 0.58)
        } else if u < 0.78 {
            mix(middle, horizon, (u - 0.58) / 0.20)
        } else {
            mix(horizon, lower, (u - 0.78) / 0.22)
        };
        let y = r.top() + r.height() * i as f32 / bands as f32;
        let next_y = r.top() + r.height() * (i + 1) as f32 / bands as f32 + 1.0;
        p.rect_filled(
            Rect::from_min_max(pos2(r.left(), y), pos2(r.right(), next_y)),
            0.0,
            color,
        );
    }

    let sun = pos2(r.left() + r.width() * 0.68, r.top() + r.height() * 0.59);
    p.circle_filled(sun, 76.0, Color32::from_rgba_unmultiplied(255, 164, 119, 8));
    p.circle_filled(sun, 59.0, Color32::from_rgba_unmultiplied(255, 177, 126, 22));
    p.circle_filled(sun, 43.0, Color32::from_rgb(255, 196, 144));

    // Distant hills are deliberately simple and low contrast.
    for (layer, color, base, amplitude, step) in [
        (0u32, Color32::from_rgb(100, 66, 83), 0.73, 72.0, 28.0),
        (1u32, Color32::from_rgb(48, 43, 58), 0.84, 44.0, 22.0),
    ] {
        let mut x = 0.0;
        while x < r.width() {
            let u = x / r.width().max(1.0);
            let wave = (u * 5.2 + layer as f32 * 1.7).sin() * 0.6
                + (u * 11.0 + layer as f32).sin() * 0.22;
            let y = r.top() + r.height() * base
                - ((wave + 0.75).max(0.0) * amplitude / 8.0).floor() * 8.0;
            let rect = Rect::from_min_max(
                pos2(r.left() + x, y),
                pos2((r.left() + x + step).min(r.right()), r.bottom()),
            );
            p.rect_filled(rect, 0.0, color);
            x += step;
        }
    }

    // A few dark fir silhouettes frame the edge, instead of filling the scene.
    for (i, u, height) in [
        (0usize, 0.07f32, 72.0f32),
        (1, 0.16, 52.0),
        (2, 0.88, 62.0),
        (3, 0.96, 86.0),
    ] {
        let x = r.left() + r.width() * u;
        let ground = r.top() + r.height() * (0.88 + (i % 2) as f32 * 0.025);
        let half = height * 0.22;
        let color = if i % 2 == 0 {
            Color32::from_rgb(22, 37, 49)
        } else {
            Color32::from_rgb(29, 39, 53)
        };
        for tier in 0..3 {
            let y = ground - height + tier as f32 * height * 0.24;
            let width = half * (1.0 - tier as f32 * 0.20);
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(x, y),
                    pos2(x - width, y + height * 0.38),
                    pos2(x + width, y + height * 0.38),
                ],
                color,
                Stroke::NONE,
            ));
        }
    }

    // Fine, slow snow; kept sparse so the interface remains readable.
    for i in 0..42u32 {
        let h = i.wrapping_mul(2_654_435_761);
        let depth = (h >> 8 & 2) as f32;
        let x = (h % 1000) as f32 / 1000.0 * r.width()
            + (t * 0.24 + i as f32).sin() * 7.0;
        let y = ((h >> 10) % 1000) as f32 / 1000.0 * r.height()
            + t * (9.0 + depth * 4.0);
        let pos = pos2(
            r.left() + x.rem_euclid(r.width().max(1.0)),
            r.top() + y % r.height().max(1.0),
        );
        p.circle_filled(pos, 0.7 + depth * 0.3, Color32::from_white_alpha(58 + depth as u8 * 24));
    }
}
fn panel(p: &Painter, r: Rect) {
    p.rect_filled(r.translate(vec2(0.0, 5.0)).expand(1.0), 20.0, Color32::from_black_alpha(52));
    p.rect_filled(r, 19.0, Color32::from_rgba_unmultiplied(28, 23, 34, 222));
    p.rect_stroke(
        r,
        19.0,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(236, 185, 157, 54)),
    );
}

/// Кнопка з плавним підсвічуванням.
fn button(ui: &mut egui::Ui, r: Rect, label: &str, primary: bool) -> bool {
    let resp = ui.interact(r, ui.id().with(label), Sense::click());
    let hovered = ui.ctx().animate_bool(resp.id, resp.hovered());
    let fill = if primary {
        mix(
            Color32::from_rgb(151, 83, 75),
            Color32::from_rgb(180, 100, 81),
            hovered,
        )
    } else {
        mix(
            Color32::from_rgb(42, 34, 45),
            Color32::from_rgb(61, 45, 51),
            hovered,
        )
    };
    let p = ui.painter();
    p.rect_filled(r, 12.0, fill);
    p.rect_stroke(r, 12.0, Stroke::new(1.0, alpha(ACCENT, (38.0 + 70.0 * hovered) as u8)));
    p.text(r.center(), Align2::CENTER_CENTER, label, semi(13.0), TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
fn play_button(ui: &mut egui::Ui, r: Rect, _t: f32) -> bool {
    let resp = ui.interact(r, ui.id().with("play"), Sense::click());
    let hovered = ui.ctx().animate_bool(resp.id, resp.hovered());
    let fill = mix(
        Color32::from_rgb(159, 86, 72),
        Color32::from_rgb(190, 105, 79),
        hovered,
    );
    let p = ui.painter();
    p.rect_filled(r, 18.0, fill);
    p.rect_stroke(r, 18.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 210, 176, 76)));
    let icon = pos2(r.left() + 38.0, r.center().y);
    p.add(egui::Shape::convex_polygon(
        vec![icon + vec2(-5.0, -8.0), icon + vec2(8.0, 0.0), icon + vec2(-5.0, 8.0)],
        Color32::WHITE,
        Stroke::NONE,
    ));
    p.text(
        pos2(r.center().x + 10.0, r.center().y),
        Align2::CENTER_CENTER,
        "LAUNCH GAME",
        semi(20.0),
        Color32::WHITE,
    );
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
    p.rect_filled(r, 14.0, Color32::from_rgba_unmultiplied(25, 19, 28, 216));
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
        p.rect_filled(side, Rounding { nw: 16.0, sw: 16.0, ne: 0.0, se: 0.0 }, Color32::from_rgb(21, 18, 29));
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
        for (i, (tab, label)) in [(Tab::Home, "Home"), (Tab::Skin, "Skin"), (Tab::Settings, "Settings")].into_iter().enumerate() {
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
        p.text(o + vec2(40.0, 72.0), Align2::LEFT_TOP, "FROST CLIENT  /  WINTER UPDATE", semi(12.0), ACCENT);
        p.text(o + vec2(38.0, 100.0), Align2::LEFT_TOP, "Ready when\nyou are.", heavy(48.0), TEXT);

        let card = Rect::from_min_size(o + vec2(40.0, 236.0), vec2(286.0, 72.0));
        panel(&p, card);
        avatar(&p, tex, Rect::from_min_size(card.min + vec2(16.0, 14.0), vec2(44.0, 44.0)));
        let nick = if self.cfg.nick.is_empty() { "No username" } else { &self.cfg.nick };
        p.text(card.min + vec2(76.0, 18.0), Align2::LEFT_TOP, nick, semi(17.0), TEXT);
        p.text(card.min + vec2(76.0, 43.0), Align2::LEFT_TOP, "Click to customize your skin", regular(11.0), MUTED);
        if ui.interact(card, ui.id().with("card"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.tab = Tab::Skin;
            self.tab_since = ui.input(|i| i.time);
        }

        let mut x = o.x + 40.0;
        for (ok, label) in [
            (self.forge.is_some(), if self.forge.is_some() { "Forge 1.20.1" } else { "Forge not found" }),
            (self.installed, if self.installed { "Mod installed" } else { "Mod not installed" }),
        ] {
            x += chip(&p, pos2(x, o.y + 320.0), label, if ok { GOOD } else { WARN }) + 8.0;
        }

        let area = Rect::from_min_size(pos2(r.right() - 320.0, o.y + 60.0), vec2(280.0, 400.0));
        self.model(ui, tex, area, 9.6, t);

        if self.launching.is_none()
            && play_button(ui, Rect::from_min_size(o + vec2(40.0, 468.0), vec2(300.0, 66.0)), t)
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
        p.text(left.center_bottom() - vec2(0.0, 22.0), Align2::CENTER_CENTER, "Drag to rotate", regular(12.0), MUTED);

        let right = Rect::from_min_size(r.min + vec2(352.0, 56.0), vec2(r.width() - 384.0, 510.0));
        panel(&p, right);
        let o = right.min + vec2(28.0, 28.0);
        let w = right.width() - 56.0;
        p.text(o, Align2::LEFT_TOP, "Your skin", heavy(24.0), TEXT);
        p.text(o + vec2(0.0, 48.0), Align2::LEFT_TOP, "Minecraft username", semi(12.0), MUTED);
        ui.put(
            Rect::from_min_size(o + vec2(0.0, 70.0), vec2(w, 40.0)),
            egui::TextEdit::singleline(&mut self.cfg.nick).font(semi(16.0)).margin(vec2(12.0, 10.0)),
        );
        let label = if self.loading.is_some() { "Loading..." } else { "Load skin" };
        if button(ui, Rect::from_min_size(o + vec2(0.0, 122.0), vec2(w, 42.0)), label, true) && self.loading.is_none() {
            self.fetch(ui.ctx());
        }
        if button(ui, Rect::from_min_size(o + vec2(0.0, 174.0), vec2(w, 42.0)), "Choose PNG file", false) {
            #[cfg(windows)]
            if let Some(f) = rfd::FileDialog::new().add_filter("Skin", &["png"]).pick_file() {
                self.open_file(f);
            }
        }
        let slim_label = if self.skin.slim { "Slim arms (Alex)" } else { "Classic arms (Steve)" };
        if button(ui, Rect::from_min_size(o + vec2(0.0, 226.0), vec2(w, 42.0)), slim_label, false) {
            self.skin.slim = !self.skin.slim;
            self.save_skin();
        }
        p.text(o + vec2(0.0, 290.0), Align2::LEFT_TOP, "You can also drag a PNG into this window.\nOnly you can see this local skin in-game.", regular(12.0), MUTED);
        ui.put(
            Rect::from_min_size(o + vec2(0.0, 342.0), vec2(w, 24.0)),
            egui::Hyperlink::from_label_and_url("Change your official skin on minecraft.net", "https://www.minecraft.net/msaprofile/mygames/editskin"),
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
        p.text(o, Align2::LEFT_TOP, "Settings", heavy(24.0), TEXT);

        p.text(o + vec2(0.0, 52.0), Align2::LEFT_TOP, "Minecraft game folder", semi(12.0), MUTED);
        let edit = ui.put(
            Rect::from_min_size(o + vec2(0.0, 74.0), vec2(w, 38.0)),
            egui::TextEdit::singleline(&mut self.cfg.dir).margin(vec2(12.0, 10.0)),
        );
        if edit.changed() { self.rescan(); }
        let (found, color) = match &self.forge {
            Some(name) => (format!("Found Forge version: {name}"), GOOD),
            None => ("Forge 1.20.1 was not found in this folder".to_owned(), WARN),
        };
        p.text(o + vec2(0.0, 122.0), Align2::LEFT_TOP, found, semi(12.0), color);

        p.text(o + vec2(0.0, 162.0), Align2::LEFT_TOP, "Minecraft launcher", semi(12.0), MUTED);
        ui.put(
            Rect::from_min_size(o + vec2(0.0, 184.0), vec2(w, 36.0)),
            egui::TextEdit::singleline(&mut self.cfg.launcher)
                .hint_text("Blank = official Minecraft Launcher")
                .margin(vec2(12.0, 9.0)),
        );
        if button(ui, Rect::from_min_size(o + vec2(0.0, 228.0), vec2(164.0, 36.0)), "Browse launcher...", false) {
            #[cfg(windows)]
            if let Some(f) = rfd::FileDialog::new().add_filter("Launcher", &["exe", "jar"]).pick_file() {
                self.cfg.launcher = f.to_string_lossy().into_owned();
                game::save_config(&self.cfg);
            }
        }
        if button(ui, Rect::from_min_size(o + vec2(174.0, 228.0), vec2(130.0, 36.0)), "Save settings", true) {
            game::save_config(&self.cfg);
            self.rescan();
            self.status = ("Settings saved".into(), GOOD);
        }

        p.text(o + vec2(0.0, 282.0), Align2::LEFT_TOP, "Memory for Minecraft (official launcher profile)", semi(12.0), MUTED);
        let slider = ui.put(
            Rect::from_min_size(o + vec2(0.0, 306.0), vec2(360.0, 24.0)),
            egui::Slider::new(&mut self.cfg.ram, 2..=16).suffix(" GB"),
        );
        if slider.changed() { game::save_config(&self.cfg); }
        p.text(o + vec2(0.0, 340.0), Align2::LEFT_TOP, "Performance mods (Embeddium and others)", semi(12.0), MUTED);
        let label = if self.boosting.is_some() { "Downloading..." } else { "Install performance mods" };
        if button(ui, Rect::from_min_size(o + vec2(0.0, 362.0), vec2(260.0, 40.0)), label, true) && self.boosting.is_none() {
            let (tx, rx) = mpsc::channel();
            let (dir, ctx) = (PathBuf::from(&self.cfg.dir), ui.ctx().clone());
            std::thread::spawn(move || {
                let _ = tx.send(crate::boost::install(&game::instance_dir(&dir)));
                ctx.request_repaint();
            });
            self.boosting = Some(rx);
            self.status = ("Downloading performance mods from Modrinth...".into(), MUTED);
        }
        let galley = p.layout(self.status.0.clone(), semi(12.0), self.status.1, w - 280.0);
        p.galley(o + vec2(276.0, 374.0), galley, self.status.1);
        p.text(o + vec2(0.0, 438.0), Align2::LEFT_TOP, "In-game: Insert — menu, R — KillAura, C — zoom", regular(12.0), MUTED);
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
                        if message == "Minecraft launcher opened" {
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
                Ok(()) => { self.status = ("Launcher opened. Select Frost Client and press Play.".into(), GOOD); self.minimize = true; },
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
