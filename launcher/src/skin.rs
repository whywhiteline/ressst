//! Скін: читання, перевірка, завантаження з Mojang і 3D-попередній перегляд.
use base64::Engine;
use eframe::egui::{self, pos2, Color32, Mesh, Pos2, TextureHandle};
use image::{imageops, Rgba, RgbaImage};

pub struct Skin {
    pub img: RgbaImage, // завжди 64x64
    pub slim: bool,
}

/// Приймає 64x64 або старий 64x32, повертає 64x64 як це робить гра.
pub fn normalize(src: RgbaImage) -> Result<RgbaImage, String> {
    let (w, h) = src.dimensions();
    if w != 64 || (h != 64 && h != 32) {
        return Err(format!("Skin must be 64x64 or 64x32, but this image is {w}x{h}"));
    }
    let mut out = RgbaImage::new(64, 64);
    imageops::replace(&mut out, &src, 0, 0);
    if h == 32 {
        // стара розкладка: ліва рука/нога = дзеркальна копія правої
        for (sx, sy, dx, dy) in [(0u32, 16u32, 16u32, 48u32), (40, 16, 32, 48)] {
            // (зсув u, зсув v, ширина, висота) для кожної грані блоку 4x12x4
            for (from_u, to_u, v, fw, fh) in [
                (4, 4, 0, 4, 4),
                (8, 8, 0, 4, 4),
                (0, 8, 4, 4, 12),
                (4, 4, 4, 4, 12),
                (8, 0, 4, 4, 12),
                (12, 12, 4, 4, 12),
            ] {
                let part = imageops::crop_imm(&src, sx + from_u, sy + v, fw, fh).to_image();
                let flipped = imageops::flip_horizontal(&part);
                imageops::replace(&mut out, &flipped, (dx + to_u) as i64, (dy + v) as i64);
            }
        }
    }
    // базовий шар у грі непрозорий
    for (x0, y0, x1, y1) in [(0, 0, 32, 16), (0, 16, 64, 32), (16, 48, 48, 64)] {
        for y in y0..y1 {
            for x in x0..x1 {
                let p = out.get_pixel_mut(x, y);
                p.0[3] = 255;
            }
        }
    }
    Ok(out)
}

pub fn from_bytes(bytes: &[u8], slim: bool) -> Result<Skin, String> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("Could not read PNG: {e}"))?
        .to_rgba8();
    Ok(Skin { img: normalize(img)?, slim })
}

/// Власний стандартний персонаж, поки нічого не завантажено.
pub fn default_skin() -> Skin {
    let mut img = RgbaImage::new(64, 64);
    let mut fill = |x: u32, y: u32, w: u32, h: u32, c: [u8; 3]| {
        for yy in y..y + h {
            for xx in x..x + w {
                let n = ((xx * 7 + yy * 13) % 5) as u8 * 3;
                img.put_pixel(xx, yy, Rgba([c[0].saturating_add(n), c[1].saturating_add(n), c[2].saturating_add(n), 255]));
            }
        }
    };
    fill(0, 0, 32, 16, [200, 220, 235]); // голова
    fill(16, 16, 24, 16, [40, 70, 120]); // тулуб
    fill(40, 16, 16, 16, [60, 100, 160]); // руки
    fill(32, 48, 16, 16, [60, 100, 160]);
    fill(0, 16, 16, 16, [30, 35, 55]); // ноги
    fill(16, 48, 16, 16, [30, 35, 55]);
    fill(9, 11, 2, 2, [40, 160, 255]); // очі
    fill(13, 11, 2, 2, [40, 160, 255]);
    Skin { img, slim: false }
}

/// Публічне API Mojang: нік -> UUID -> профіль -> посилання на скін.
pub fn fetch_by_name(name: &str) -> Result<Skin, String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 16 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("Enter a valid username (letters, numbers, and _)".into());
    }
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(10)).build();
    let get = |url: String| -> Result<serde_json::Value, String> {
        agent.get(&url).call().map_err(|e| match e {
            ureq::Error::Status(404, _) => format!("Minecraft profile {name} was not found"),
            e => format!("Network error: {e}"),
        })?
        .into_json()
        .map_err(|e| format!("Invalid server response: {e}"))
    };
    let user = get(format!("https://api.mojang.com/users/profiles/minecraft/{name}"))?;
    let id = user["id"].as_str().ok_or("Player not found")?;
    let profile = get(format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}"))?;
    let b64 = profile["properties"][0]["value"].as_str().ok_or("No skin data was returned")?;
    let raw = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    let tex: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let skin = &tex["textures"]["SKIN"];
    let url = skin["url"].as_str().ok_or("This player uses a default skin")?.replace("http://", "https://");
    let slim = skin["metadata"]["model"].as_str() == Some("slim");
    let mut bytes = Vec::new();
    use std::io::Read;
    agent.get(&url).call().map_err(|e| e.to_string())?
        .into_reader().take(1 << 20)
        .read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    from_bytes(&bytes, slim)
}

/// Малює модель гравця з текстурою, повернуту на yaw.
pub fn draw(painter: &egui::Painter, tex: &TextureHandle, center: Pos2, scale: f32, yaw: f32, slim: bool, time: f32) {
    let aw = if slim { 3.0 } else { 4.0 };
    let swing = (time * 1.6).sin() * 0.06;
    // (мін. кут, розмір, uv бази, uv верхнього шару, кут хитання)
    let parts: [([f32; 3], [f32; 3], [f32; 2], [f32; 2], f32); 6] = [
        ([-4.0, 8.0, -4.0], [8.0, 8.0, 8.0], [0.0, 0.0], [32.0, 0.0], 0.0),
        ([-4.0, -4.0, -2.0], [8.0, 12.0, 4.0], [16.0, 16.0], [16.0, 32.0], 0.0),
        ([-4.0 - aw, -4.0, -2.0], [aw, 12.0, 4.0], [40.0, 16.0], [40.0, 32.0], swing),
        ([4.0, -4.0, -2.0], [aw, 12.0, 4.0], [32.0, 48.0], [48.0, 48.0], -swing),
        ([-4.0, -16.0, -2.0], [4.0, 12.0, 4.0], [0.0, 16.0], [0.0, 32.0], -swing),
        ([0.0, -16.0, -2.0], [4.0, 12.0, 4.0], [16.0, 48.0], [0.0, 48.0], swing),
    ];
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = 0.12f32.sin_cos();
    let rot = |p: [f32; 3]| {
        let x = p[0] * cy + p[2] * sy;
        let z = -p[0] * sy + p[2] * cy;
        [x, p[1] * cp - z * sp, p[1] * sp + z * cp]
    };
    let mut order: Vec<usize> = (0..parts.len()).collect();
    let depth = |i: usize| {
        let (m, s, ..) = parts[i];
        rot([m[0] + s[0] / 2.0, m[1] + s[1] / 2.0, 0.0])[2]
    };
    order.sort_by(|&a, &b| depth(a).total_cmp(&depth(b)));

    let mut mesh = Mesh::with_texture(tex.id());
    for i in order {
        let (min, size, base, over, angle) = parts[i];
        let pivot_y = min[1] + size[1] - 2.0;
        let (sa, ca) = angle.sin_cos();
        for (uv, grow) in [(base, 0.0f32), (over, if i == 0 { 0.5 } else { 0.25 })] {
            let [w, h, d] = size;
            let (x0, y0, z0) = (min[0] - grow, min[1] - grow, min[2] - grow);
            let (x1, y1, z1) = (min[0] + w + grow, min[1] + h + grow, min[2] + d + grow);
            let [u, v] = uv;
            // кути: лівий-верх, правий-верх, правий-низ, лівий-низ
            let faces = [
                ([0.0, 0.0, 1.0], [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]], [u + d, v + d, w, h]),
                ([0.0, 0.0, -1.0], [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]], [u + 2.0 * d + w, v + d, w, h]),
                ([-1.0, 0.0, 0.0], [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]], [u, v + d, d, h]),
                ([1.0, 0.0, 0.0], [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]], [u + d + w, v + d, d, h]),
                ([0.0, 1.0, 0.0], [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], [u + d, v, w, d]),
                ([0.0, -1.0, 0.0], [[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]], [u + d + w, v, w, d]),
            ];
            for (n, corners, [fu, fv, fw, fh]) in faces {
                let n = rot(n);
                if n[2] <= 0.0 {
                    continue;
                }
                let light = (150.0 + 105.0 * n[2].max(0.0)) as u8;
                let uvs = [[fu, fv], [fu + fw, fv], [fu + fw, fv + fh], [fu, fv + fh]];
                let base_index = mesh.vertices.len() as u32;
                for (c, t) in corners.iter().zip(uvs) {
                    let dy = c[1] - pivot_y;
                    let p = rot([c[0], pivot_y + dy * ca - c[2] * sa, dy * sa + c[2] * ca]);
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: pos2(center.x + p[0] * scale, center.y - p[1] * scale),
                        uv: pos2(t[0] / 64.0, t[1] / 64.0),
                        color: Color32::from_gray(light),
                    });
                }
                mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|k| base_index + k));
            }
        }
    }
    painter.add(mesh);
}
