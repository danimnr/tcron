//! Widgets propios, pintados a mano para tener control total sobre el aspecto y las animaciones.

use crate::anim::{ease_out_cubic, lerp};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Id, Mesh,
    Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

// ───────────────────────────── Fuentes ─────────────────────────────

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let files: [(&str, &str, &'static [u8]); 5] = [
        ("p-xl", "clock-xl", include_bytes!("../assets/fonts/Poppins-ExtraLight.ttf")),
        ("p-l", "clock-l", include_bytes!("../assets/fonts/Poppins-Light.ttf")),
        ("p-r", "ui", include_bytes!("../assets/fonts/Poppins-Regular.ttf")),
        ("p-m", "ui-m", include_bytes!("../assets/fonts/Poppins-Medium.ttf")),
        ("p-m", "clock-m", include_bytes!("../assets/fonts/Poppins-Medium.ttf")),
    ];
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut loaded = std::collections::HashSet::new();
    for (data_name, family, bytes) in files {
        if loaded.insert(data_name) {
            fonts
                .font_data
                .insert(data_name.to_owned(), Arc::new(FontData::from_static(bytes)));
        }
        let mut list = vec![data_name.to_owned()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }
    // El peso "normal" del reloj reutiliza Regular.
    let mut list = vec!["p-r".to_owned()];
    list.extend(fallback.iter().cloned());
    fonts.families.insert(FontFamily::Name("clock-r".into()), list);
    ctx.set_fonts(fonts);
}

pub fn ui_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("ui".into()))
}

pub fn ui_font_m(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("ui-m".into()))
}

pub const WEIGHT_NAMES: [&str; 4] = ["Fina", "Ligera", "Normal", "Media"];

pub fn clock_font(weight: usize, size: f32) -> FontId {
    let fam = ["clock-xl", "clock-l", "clock-r", "clock-m"][weight.min(3)];
    FontId::new(size, FontFamily::Name(fam.into()))
}

// ───────────────────────────── Aspecto ─────────────────────────────

/// Colores derivados del tema actual (ya suavizados), listos para pintar.
#[derive(Clone, Copy)]
pub struct Skin {
    pub fg: [f32; 3],
    pub accent: [f32; 3],
    pub bg: [f32; 3],
    /// 0 = tema oscuro, 1 = tema claro (suavizado).
    pub light: f32,
}

fn c32(c: [f32; 3], a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (c[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        (c[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        (c[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
    )
}

impl Skin {
    pub fn fg(&self, a: f32) -> Color32 {
        c32(self.fg, a)
    }
    pub fn accent(&self, a: f32) -> Color32 {
        c32(self.accent, a)
    }
    /// Color de un icono/texto colocado sobre el color de acento.
    pub fn on_accent(&self) -> Color32 {
        let l = crate::anim::luminance(self.accent);
        if l > 0.55 { Color32::from_rgb(24, 20, 18) } else { Color32::from_rgb(250, 249, 252) }
    }
}

// ───────────────────────────── Iconos ─────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Reset,
    Lap,
    Sliders,
    Close,
    ChevUp,
    ChevDown,
}

fn stroke(color: Color32, w: f32) -> Stroke {
    Stroke::new(w, color)
}

pub fn draw_icon(p: &Painter, icon: Icon, c: Pos2, s: f32, color: Color32) {
    let w = (s * 0.14).max(1.6);
    let st = stroke(color, w);
    match icon {
        Icon::Reset => {
            // Arco de ~290° con punta de flecha.
            let r = s * 0.82;
            let a0 = -PI * 0.5 + 0.55;
            let a1 = a0 + TAU * 0.80;
            let pts: Vec<Pos2> = (0..=28)
                .map(|i| {
                    let a = lerp(a0, a1, i as f32 / 28.0);
                    c + vec2(a.cos(), a.sin()) * r
                })
                .collect();
            p.add(Shape::line(pts.clone(), st));
            let end = *pts.last().unwrap();
            let a = a1;
            let tangent = vec2(-a.sin(), a.cos());
            let normal = vec2(a.cos(), a.sin());
            let tip = end + tangent * s * 0.42;
            let b1 = end + normal * s * 0.38;
            let b2 = end - normal * s * 0.38;
            p.add(Shape::convex_polygon(vec![tip, b1, b2], color, Stroke::NONE));
            // Redondea los extremos del trazo.
            p.circle_filled(pts[0], w * 0.5, color);
        }
        Icon::Lap => {
            let x = c.x - s * 0.55;
            p.line_segment([pos2(x, c.y - s), pos2(x, c.y + s)], st);
            let flag = vec![
                pos2(x, c.y - s),
                pos2(x + s * 1.45, c.y - s * 0.62),
                pos2(x, c.y - s * 0.05),
            ];
            p.add(Shape::convex_polygon(flag, color, stroke(color, w * 0.6)));
        }
        Icon::Sliders => {
            for (i, k) in [0.35f32, 0.7, 0.2].into_iter().enumerate() {
                let y = c.y + (i as f32 - 1.0) * s * 0.78;
                p.line_segment([pos2(c.x - s, y), pos2(c.x + s, y)], st);
                let kx = c.x - s + 2.0 * s * k;
                p.circle_filled(pos2(kx, y), s * 0.27, color);
            }
        }
        Icon::Close => {
            let d = s * 0.62;
            p.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], st);
            p.line_segment([pos2(c.x - d, c.y + d), pos2(c.x + d, c.y - d)], st);
        }
        Icon::ChevUp | Icon::ChevDown => {
            let dir = if icon == Icon::ChevUp { -1.0 } else { 1.0 };
            let pts = vec![
                pos2(c.x - s * 0.75, c.y - dir * s * 0.3),
                pos2(c.x, c.y + dir * s * 0.3),
                pos2(c.x + s * 0.75, c.y - dir * s * 0.3),
            ];
            p.add(Shape::line(pts.clone(), st));
            p.circle_filled(pts[0], w * 0.5, color);
            p.circle_filled(pts[2], w * 0.5, color);
        }
    }
}

/// Icono de pantalla completa que se transforma entre "expandir" y "contraer" (m: 0..1).
pub fn draw_fullscreen_icon(p: &Painter, c: Pos2, s: f32, color: Color32, m: f32) {
    let w = (s * 0.14).max(1.6);
    let st = stroke(color, w);
    let corner = lerp(s, s * 0.42, m);
    let arm = lerp(s * 0.62, -s * 0.62, m);
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let k = pos2(c.x + sx * corner, c.y + sy * corner);
        let a = pos2(k.x - sx * arm, k.y);
        let b = pos2(k.x, k.y - sy * arm);
        p.add(Shape::line(vec![a, k, b], st));
    }
}

/// Triángulo de play ⇄ dos barras de pausa. `m`: 0 = play, 1 = pausa.
pub fn draw_play_pause(p: &Painter, c: Pos2, s: f32, color: Color32, m: f32) {
    // Dos polígonos de 4 vértices cuyo morph es continuo.
    let play_l = [vec2(-0.78, -1.0), vec2(0.0, -0.52), vec2(0.0, 0.52), vec2(-0.78, 1.0)];
    let play_r = [vec2(0.0, -0.52), vec2(0.92, 0.0), vec2(0.92, 0.0), vec2(0.0, 0.52)];
    let pause_l = [vec2(-0.72, -0.95), vec2(-0.2, -0.95), vec2(-0.2, 0.95), vec2(-0.72, 0.95)];
    let pause_r = [vec2(0.2, -0.95), vec2(0.72, -0.95), vec2(0.72, 0.95), vec2(0.2, 0.95)];
    // El triángulo está desplazado a la derecha para compensar su centro óptico.
    let shift = vec2(lerp(0.12, 0.0, m), 0.0);
    for (a, b) in [(play_l, pause_l), (play_r, pause_r)] {
        let pts: Vec<Pos2> = (0..4)
            .map(|i| c + (a[i] + (b[i] - a[i]) * m + shift) * s)
            .collect();
        // El trazo del mismo color redondea visualmente las esquinas.
        p.add(Shape::convex_polygon(pts, color, stroke(color, s * 0.2)));
    }
}

// ───────────────────────────── Botones ─────────────────────────────

pub fn hover_anim(ui: &Ui, id: Id, on: bool, t: f32) -> f32 {
    ui.ctx().animate_bool_with_time_and_easing(id, on, t, ease_out_cubic)
}

/// Botón circular de cristal con icono dibujado por `draw`. Devuelve (respuesta, factor de hover).
pub fn glass_circle(
    ui: &Ui,
    p: &Painter,
    skin: &Skin,
    id: Id,
    center: Pos2,
    r: f32,
    enabled: bool,
    draw: impl FnOnce(&Painter, Pos2, Color32),
) -> Response {
    let rect = Rect::from_center_size(center, Vec2::splat(r * 2.0));
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let hov = hover_anim(ui, id.with("hov"), enabled && resp.hovered(), 0.16);
    let down = hover_anim(ui, id.with("dn"), enabled && resp.is_pointer_button_down_on(), 0.10);
    let rr = r * (1.0 + 0.05 * hov - 0.06 * down);
    let alpha = if enabled { 1.0 } else { 0.35 };
    p.circle_filled(center, rr, skin.fg((0.06 + 0.08 * hov + 0.05 * down) * alpha));
    p.circle_stroke(center, rr - 0.5, stroke(skin.fg((0.10 + 0.08 * hov) * alpha), 1.0));
    draw(p, center, skin.fg((0.72 + 0.28 * hov) * alpha));
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn icon_circle(ui: &Ui, p: &Painter, skin: &Skin, id: Id, c: Pos2, r: f32, icon: Icon, enabled: bool) -> Response {
    glass_circle(ui, p, skin, id, c, r, enabled, |p, c, col| draw_icon(p, icon, c, r * 0.36, col))
}

/// Chip / píldora de selección con transición suave.
pub fn chip(ui: &Ui, p: &Painter, skin: &Skin, id: Id, rect: Rect, label: &str, selected: bool, font: FontId) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let hov = hover_anim(ui, id.with("hov"), resp.hovered(), 0.15);
    let sel = hover_anim(ui, id.with("sel"), selected, 0.28);
    let radius = CornerRadius::from(rect.height() * 0.5);
    let fill = skin.fg(0.05 + 0.05 * hov);
    p.rect_filled(rect, radius, fill);
    if sel > 0.001 {
        p.rect_filled(rect, radius, skin.accent(0.20 * sel));
        p.rect_stroke(rect, radius, stroke(skin.accent(0.75 * sel), 1.2), StrokeKind::Inside);
    } else {
        p.rect_stroke(rect, radius, stroke(skin.fg(0.07 + 0.07 * hov), 1.0), StrokeKind::Inside);
    }
    let text_col = Color32::from_rgba_unmultiplied(
        lerp(skin.fg(0.72).r() as f32, skin.fg(1.0).r() as f32, sel.max(hov * 0.6)) as u8,
        lerp(skin.fg(0.72).g() as f32, skin.fg(1.0).g() as f32, sel.max(hov * 0.6)) as u8,
        lerp(skin.fg(0.72).b() as f32, skin.fg(1.0).b() as f32, sel.max(hov * 0.6)) as u8,
        (lerp(0.72, 1.0, sel.max(hov * 0.6)) * 255.0) as u8,
    );
    p.text(rect.center(), Align2::CENTER_CENTER, label, font, text_col);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

// ──────────────────────── Widgets del panel de ajustes ────────────────────────

pub fn section(ui: &mut Ui, skin: &Skin, title: &str) {
    ui.add_space(14.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let spaced: String = title.to_uppercase().chars().flat_map(|c| [c, '\u{200A}']).collect();
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, spaced, ui_font_m(10.5), skin.fg(0.45));
    ui.add_space(4.0);
}

/// Fila de chips con salto de línea. Devuelve el índice pulsado.
pub fn chip_row(ui: &mut Ui, skin: &Skin, id: &str, items: &[&str], selected: usize) -> Option<usize> {
    let avail = ui.available_width();
    let h = 30.0;
    let gap = 7.0;
    let font = ui_font(12.5);
    // Distribución: primero medimos y luego pintamos fila a fila.
    let widths: Vec<f32> = items
        .iter()
        .map(|t| ui.painter().layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x + 26.0)
        .collect();
    let mut lines: Vec<Vec<usize>> = vec![vec![]];
    let mut x = 0.0;
    for (i, w) in widths.iter().enumerate() {
        if x + w > avail && !lines.last().unwrap().is_empty() {
            lines.push(vec![]);
            x = 0.0;
        }
        lines.last_mut().unwrap().push(i);
        x += w + gap;
    }
    let total_h = lines.len() as f32 * (h + gap) - gap;
    let (area, _) = ui.allocate_exact_size(vec2(avail, total_h), Sense::hover());
    let p = ui.painter().clone();
    let mut clicked = None;
    for (li, line) in lines.iter().enumerate() {
        let mut x = area.left();
        for &i in line {
            let rect = Rect::from_min_size(pos2(x, area.top() + li as f32 * (h + gap)), vec2(widths[i], h));
            if chip(ui, &p, skin, Id::unique((id, i)), rect, items[i], i == selected, font.clone()).clicked() {
                clicked = Some(i);
            }
            x += widths[i] + gap;
        }
    }
    clicked
}

pub fn toggle(ui: &mut Ui, skin: &Skin, id: &str, label: &str, value: &mut bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let id = Id::unique(("toggle", id));
    let resp = ui.interact(rect, id, Sense::click());
    let hov = hover_anim(ui, id.with("h"), resp.hovered(), 0.15);
    let on = hover_anim(ui, id.with("on"), *value, 0.25);
    let p = ui.painter();
    p.text(rect.left_center(), Align2::LEFT_CENTER, label, ui_font(13.5), skin.fg(0.78 + 0.22 * hov));
    let tr = Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), vec2(42.0, 24.0));
    let rad = CornerRadius::from(12.0);
    p.rect_filled(tr, rad, skin.fg(0.12 + 0.04 * hov));
    p.rect_filled(tr, rad, skin.accent(0.95 * on));
    let kx = lerp(tr.left() + 12.0, tr.right() - 12.0, on);
    let kr = 9.0 + 0.8 * hover_anim(ui, id.with("d"), resp.is_pointer_button_down_on(), 0.1);
    p.circle_filled(pos2(kx, tr.center().y + 0.6), kr, Color32::from_black_alpha((50.0 * 1.0) as u8));
    let knob = Color32::from_rgb(
        lerp(skin.fg[0] * 255.0, 255.0, on) as u8,
        lerp(skin.fg[1] * 255.0, 255.0, on) as u8,
        lerp(skin.fg[2] * 255.0, 255.0, on) as u8,
    );
    p.circle_filled(pos2(kx, tr.center().y), kr, if skin.light > 0.5 && on < 0.5 { Color32::WHITE } else { knob });
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *value = !*value;
        return true;
    }
    false
}

pub fn slider(
    ui: &mut Ui,
    skin: &Skin,
    id: &str,
    label: &str,
    value: &mut f32,
    range: (f32, f32),
    fmt: impl Fn(f32) -> String,
) -> bool {
    slider_impl(ui, skin, id, label, value, range, fmt, None)
}

/// Slider con pista en arcoíris (selector de tono).
pub fn hue_slider(ui: &mut Ui, skin: &Skin, id: &str, label: &str, value: &mut f32) -> bool {
    slider_impl(ui, skin, id, label, value, (0.0, 360.0), |v| format!("{:.0}°", v), Some(()))
}

fn slider_impl(
    ui: &mut Ui,
    skin: &Skin,
    id: &str,
    label: &str,
    value: &mut f32,
    range: (f32, f32),
    fmt: impl Fn(f32) -> String,
    rainbow: Option<()>,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let id = Id::unique(("slider", id));
    let track = Rect::from_min_max(pos2(rect.left() + 8.0, rect.bottom() - 15.0), pos2(rect.right() - 8.0, rect.bottom() - 9.0));
    let hit = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 28.0), rect.right_bottom());
    let resp = ui.interact(hit, id, Sense::click_and_drag());
    let hov = hover_anim(ui, id.with("h"), resp.hovered() || resp.dragged(), 0.15);
    let mut changed = false;
    if resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let nv = lerp(range.0, range.1, t);
            if (nv - *value).abs() > 1e-4 {
                *value = nv;
                changed = true;
            }
        }
    }
    let t = ((*value - range.0) / (range.1 - range.0)).clamp(0.0, 1.0);
    let p = ui.painter();
    p.text(rect.left_top() + vec2(0.0, 9.0), Align2::LEFT_CENTER, label, ui_font(13.5), skin.fg(0.78 + 0.22 * hov));
    p.text(rect.right_top() + vec2(0.0, 9.0), Align2::RIGHT_CENTER, fmt(*value), ui_font(12.5), skin.fg(0.5 + 0.3 * hov));
    let rad = CornerRadius::from(track.height() * 0.5);
    if rainbow.is_some() {
        let mut mesh = Mesh::default();
        let n = 36;
        for i in 0..=n {
            let x = lerp(track.left(), track.right(), i as f32 / n as f32);
            let col = c32(crate::anim::hsv_to_rgb(i as f32 / n as f32 * 360.0, 0.75, 0.95), 0.9);
            let col = col.gamma_multiply(ui.opacity());
            mesh.colored_vertex(pos2(x, track.top()), col);
            mesh.colored_vertex(pos2(x, track.bottom()), col);
            if i > 0 {
                let b = (i * 2) as u32;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b - 1, b + 1, b);
            }
        }
        p.add(Shape::mesh(mesh));
    } else {
        p.rect_filled(track, rad, skin.fg(0.13));
        let fill = Rect::from_min_max(track.min, pos2(lerp(track.left(), track.right(), t), track.bottom()));
        p.rect_filled(fill, rad, skin.accent(0.95));
    }
    let kx = lerp(track.left(), track.right(), t);
    let kr = 7.0 + 2.0 * hover_anim(ui, id.with("k"), resp.hovered() || resp.dragged(), 0.14);
    p.circle_filled(pos2(kx, track.center().y + 1.0), kr + 1.0, Color32::from_black_alpha(46));
    p.circle_filled(pos2(kx, track.center().y), kr, if skin.light > 0.5 { Color32::WHITE } else { Color32::from_rgb(250, 250, 252) });
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Muestra de paleta: círculo con degradado diagonal c0→c1→c2.
pub fn swatch(ui: &Ui, p: &Painter, skin: &Skin, id: Id, center: Pos2, r: f32, cols: [[f32; 3]; 3], selected: bool) -> Response {
    let rect = Rect::from_center_size(center, Vec2::splat(r * 2.0 + 8.0));
    let resp = ui.interact(rect, id, Sense::click());
    let hov = hover_anim(ui, id.with("h"), resp.hovered(), 0.16);
    let sel = hover_anim(ui, id.with("s"), selected, 0.3);
    let rr = r * (1.0 + 0.06 * hov);
    // Disco con degradado: malla en abanico con color por vértice.
    let mut mesh = Mesh::default();
    let n = 40;
    let op = ui.opacity();
    let center_col = c32(cols[1], 1.0).gamma_multiply(op);
    mesh.colored_vertex(center, center_col);
    for i in 0..=n {
        let a = i as f32 / n as f32 * TAU;
        let dir = vec2(a.cos(), a.sin());
        // Proyección sobre la diagonal para escoger el color.
        let d = (dir.x * 0.7071 + dir.y * -0.7071) * 0.5 + 0.5;
        let col = if d < 0.5 {
            crate::anim::mix_rgb(cols[0], cols[1], d * 2.0)
        } else {
            crate::anim::mix_rgb(cols[1], cols[2], (d - 0.5) * 2.0)
        };
        mesh.colored_vertex(center + dir * rr, c32(col, 1.0).gamma_multiply(op));
        if i > 0 {
            mesh.add_triangle(0, i as u32, i as u32 + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    p.circle_stroke(center, rr, stroke(skin.fg(0.18), 1.0));
    if sel > 0.001 {
        p.circle_stroke(center, rr + 4.0, stroke(skin.accent(sel), 2.0));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
