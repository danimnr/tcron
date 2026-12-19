use crate::anim::*;
use crate::audio;
use crate::bg::{BgParams, GlBg};
use crate::clock::*;
use crate::power;
use crate::settings::{DigitAnim, Settings, TextTone};
use crate::theme::{self, CUSTOM, PALETTES, Palette, STYLE_BLACK, STYLE_NAMES, style_is_static};
use crate::sink::Sink;
use crate::widgets::*;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Id, Key, Mesh, Modifiers, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, ViewportCommand, pos2, vec2,
};
use eframe::egui_glow;
use eframe::egui::emath::TSTransform;
use std::sync::Arc;
use std::time::Duration;

/// A partir de este índice los fondos se animan con fluidez (repintado a la tasa de la pantalla).
const FULL_RATE_FROM: usize = 3;
const DIGIT_ANIM_SECS: f64 = 0.62;
const SEP_EM: f32 = 0.36;
const CENTI_SCALE: f32 = 0.40;
const DRAWER_W: f32 = 344.0;
const PRESETS_MIN: [u64; 7] = [5, 10, 15, 25, 45, 60, 90];

// ───────────────────────────── Estado auxiliar ─────────────────────────────

#[derive(Clone, Copy)]
struct Metrics {
    /// Ancho de celda (el dígito más ancho) en em.
    cell_em: f32,
    /// Centro vertical de la tinta de un dígito respecto a la parte superior de su galley, en em.
    ink_mid_em: f32,
    /// Alto de la tinta de un dígito en em.
    ink_h_em: f32,
}

#[derive(Clone, Copy, Default)]
struct Digit {
    cur: u8,
    prev: u8,
    t0: f64,
    init: bool,
}

#[derive(Default)]
struct Crossfade {
    cur: String,
    prev: String,
    t0: f64,
}

impl Crossfade {
    fn set(&mut self, s: &str, now: f64) {
        if self.cur != s {
            self.prev = std::mem::replace(&mut self.cur, s.to_owned());
            self.t0 = now;
        }
    }
}

struct Hold {
    id: Id,
    start: f64,
    last: f64,
}

struct ClockGeom {
    size: f32,
    left: f32,
    right: f32,
    yc: f32,
    /// Rectángulos (x) de los grupos h / m / s, para editar la cuenta atrás.
    groups: [(f32, f32); 3],
}

pub struct App {
    s: Settings,
    saved: Settings,
    dirty_at: Option<f64>,
    clock: Clock,
    gl_bg: Option<Arc<GlBg>>,

    pal: [SmoothRgb; 3],
    light: Smooth,
    black_mix: Smooth,
    text_rgb: SmoothRgb,
    style_a: usize,
    style_b: usize,
    style_mix: Smooth,
    speed: Smooth,
    anim_t: f32,
    chrome: Smooth,
    drawer: Smooth,
    laps_vis: Smooth,
    hours_vis: Smooth,
    centis_vis: Smooth,
    presets_vis: Smooth,
    seg: Smooth,
    fs_morph: Smooth,
    pp: Smooth,
    pulse: Smooth,
    progress: Smooth,
    clock_alpha: Smooth,

    last_activity: f64,
    cursor_hidden: bool,
    fullscreen: bool,
    drawer_open: bool,

    digits: [Digit; 6],
    metrics: [Option<Metrics>; 4],
    label: Crossfade,
    finish_t: Option<f64>,
    last_title: String,
    awake: bool,
    hold: Option<Hold>,
    first_frame: bool,
    size_s: Smooth,
    win_w: f32,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        cc.egui_ctx.global_style_mut(|st| {
            st.spacing.scroll = egui::style::ScrollStyle::floating();
            st.animation_time = 0.2;
        });

        let s = Settings::load();
        let gl_bg = cc.gl.as_ref().and_then(|gl| GlBg::new(gl)).map(Arc::new);

        let pal = palette_of(&s);
        let clock = Clock::new(s.mode, s.countdown_secs);
        Self {
            saved: s.clone(),
            dirty_at: None,
            clock,
            gl_bg,
            pal: [SmoothRgb::new(pal.c0), SmoothRgb::new(pal.c1), SmoothRgb::new(pal.c2)],
            light: Smooth::new(if pal.light && s.style != STYLE_BLACK { 1.0 } else { 0.0 }),
            black_mix: Smooth::new((s.style == STYLE_BLACK) as u32 as f32),
            text_rgb: SmoothRgb::new(text_target(&s, &pal)),
            style_a: s.style,
            style_b: s.style,
            style_mix: Smooth::new(0.0),
            speed: Smooth::new(s.anim_speed),
            anim_t: 0.0,
            chrome: Smooth::new(1.0),
            drawer: Smooth::new(0.0),
            laps_vis: Smooth::new(0.0),
            hours_vis: Smooth::new(0.0),
            centis_vis: Smooth::new(if s.show_centis { 1.0 } else { 0.0 }),
            presets_vis: Smooth::new(0.0),
            seg: Smooth::new(if s.mode == Mode::Stopwatch { 0.0 } else { 1.0 }),
            fs_morph: Smooth::new(0.0),
            pp: Smooth::new(0.0),
            pulse: Smooth::new(0.0),
            progress: Smooth::new(0.0),
            clock_alpha: Smooth::new(1.0),
            last_activity: 0.0,
            cursor_hidden: false,
            fullscreen: false,
            drawer_open: false,
            digits: [Digit::default(); 6],
            metrics: [None; 4],
            label: Crossfade::default(),
            finish_t: None,
            last_title: String::new(),
            awake: false,
            hold: None,
            first_frame: true,
            size_s: Smooth::new(0.0),
            win_w: 1200.0,
            s,
        }
    }

    fn palette(&self) -> Palette {
        palette_of(&self.s)
    }

    // ───────────────────────────── Lógica por frame ─────────────────────────────

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let key = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if key(Key::Space) || key(Key::Enter) {
            self.clock.toggle();
        }
        if key(Key::R) {
            self.clock.reset();
        }
        if key(Key::L) && self.clock.mode == Mode::Stopwatch {
            self.clock.stopwatch.lap();
        }
        if key(Key::F) || key(Key::F11) {
            self.set_fullscreen(ctx, !self.fullscreen);
        }
        if key(Key::M) {
            self.set_mode(match self.clock.mode {
                Mode::Stopwatch => Mode::Countdown,
                Mode::Countdown => Mode::Stopwatch,
            });
        }
        if key(Key::B) {
            self.s.style = (self.s.style + 1) % STYLE_NAMES.len();
        }
        if key(Key::T) {
            self.s.palette = (self.s.palette + 1) % (PALETTES.len() + 1);
        }
        if key(Key::S) {
            self.drawer_open = !self.drawer_open;
        }
        if key(Key::Escape) {
            if self.drawer_open {
                self.drawer_open = false;
            } else if self.fullscreen {
                self.set_fullscreen(ctx, false);
            }
        }
    }

    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
    }

    fn set_mode(&mut self, mode: Mode) {
        self.clock.mode = mode;
        self.s.mode = mode;
    }

    fn adjust_group(&mut self, group: usize, delta: i64) {
        let t = self.clock.countdown.total().as_secs() as i64;
        let (mut h, mut m, mut s) = (t / 3600, (t / 60) % 60, t % 60);
        match group {
            0 => h = (h + delta).rem_euclid(100),
            1 => m = (m + delta).rem_euclid(60),
            _ => s = (s + delta).rem_euclid(60),
        }
        self.set_countdown_secs((h * 3600 + m * 60 + s) as u64);
    }

    fn set_countdown_secs(&mut self, secs: u64) {
        self.clock.countdown.set_total(Duration::from_secs(secs));
        self.s.countdown_secs = self.clock.countdown.total().as_secs();
    }

    /// Pulsación con repetición al mantener. Devuelve `true` cuando hay que aplicar un paso.
    fn pressed_step(&mut self, resp: &Response, now: f64) -> bool {
        if resp.is_pointer_button_down_on() {
            match &mut self.hold {
                Some(h) if h.id == resp.id => {
                    if now - h.start > 0.45 && now - h.last > 0.07 {
                        h.last = now;
                        return true;
                    }
                }
                _ => {
                    self.hold = Some(Hold { id: resp.id, start: now, last: now });
                    return true;
                }
            }
        } else if self.hold.as_ref().is_some_and(|h| h.id == resp.id) {
            self.hold = None;
        }
        false
    }

    /// Avanza todas las animaciones. Devuelve `true` si algo sigue en movimiento.
    fn step_animations(&mut self, dt: f32, now: f64) -> bool {
        let mut moving = false;
        let pal = self.palette();

        // Colores y modo claro/oscuro: transición lenta y elegante.
        self.pal[0].set_target(pal.c0);
        self.pal[1].set_target(pal.c1);
        self.pal[2].set_target(pal.c2);
        for c in &mut self.pal {
            moving |= c.step(dt, 3.0);
        }
        self.light.set_target(if pal.light && self.s.style != STYLE_BLACK { 1.0 } else { 0.0 });
        moving |= self.light.step(dt, 3.0);
        self.black_mix.set_target((self.s.style == STYLE_BLACK) as u32 as f32);
        moving |= self.black_mix.step(dt, 3.0);
        self.text_rgb.set_target(text_target_smooth(&self.s, &pal, self.light.value, self.pal[2].get()));
        moving |= self.text_rgb.step(dt, 6.0);

        // Fundido entre estilos de fondo.
        if self.s.style != self.style_b {
            self.style_a = if self.style_mix.value > 0.5 { self.style_b } else { self.style_a };
            self.style_b = self.s.style;
            self.style_mix.snap(0.0);
            self.style_mix.set_target(1.0);
        }
        if self.style_mix.target > 0.5 {
            moving |= self.style_mix.step(dt, 2.6);
            if self.style_mix.value > 0.999 {
                self.style_a = self.style_b;
                self.style_mix.snap(0.0);
            }
        }

        self.speed.set_target(self.s.anim_speed);
        moving |= self.speed.step(dt, 4.0);
        self.anim_t += dt * self.speed.value;

        // Visibilidad de elementos.
        let (h, ..) = split_hmsc(self.clock.display());
        let hours = self.s.always_hours
            || h > 0
            || (self.clock.mode == Mode::Countdown
                && (self.clock.countdown.total() >= Duration::from_secs(3600) || self.clock.countdown.state() == RunState::Idle));
        self.hours_vis.set_target(hours as u32 as f32);
        moving |= self.hours_vis.step(dt, 7.0);
        self.centis_vis.set_target(self.s.show_centis as u32 as f32);
        moving |= self.centis_vis.step(dt, 7.0);
        let editing = self.clock.mode == Mode::Countdown && self.clock.countdown.state() == RunState::Idle;
        self.presets_vis.set_target(editing as u32 as f32);
        moving |= self.presets_vis.step(dt, 8.0);
        self.laps_vis.set_target(
            (self.clock.mode == Mode::Stopwatch
                && !self.clock.stopwatch.laps.is_empty()
                && !(self.drawer_open && self.win_w < 1500.0)) as u32 as f32,
        );
        moving |= self.laps_vis.step(dt, 7.0);
        self.seg.set_target(if self.clock.mode == Mode::Stopwatch { 0.0 } else { 1.0 });
        moving |= self.seg.step(dt, 11.0);
        self.fs_morph.set_target(self.fullscreen as u32 as f32);
        moving |= self.fs_morph.step(dt, 10.0);
        self.pp.set_target((self.clock.state() == RunState::Running) as u32 as f32);
        moving |= self.pp.step(dt, 14.0);
        self.drawer.set_target(self.drawer_open as u32 as f32);
        moving |= self.drawer.step(dt, 9.0);
        moving |= self.pulse.step(dt, 1.4);

        // Progreso.
        let target = match self.clock.mode {
            Mode::Countdown => 1.0 - self.clock.countdown.progress(),
            Mode::Stopwatch => {
                let (_, _, s, c) = split_hmsc(self.clock.display());
                (s as f32 + c as f32 / 100.0) / 60.0
            }
        };
        let target = if self.clock.state() == RunState::Idle && self.clock.mode == Mode::Stopwatch { 0.0 } else { target };
        self.progress.set_target(target);
        // Con el reloj en marcha seguimos al valor casi 1:1; los saltos (reset, vuelta a 0) se suavizan.
        let k = if (self.progress.value - target).abs() < 0.03 { 60.0 } else { 9.0 };
        moving |= self.progress.step(dt, k);

        // Opacidad de la interfaz y cursor.
        let idle_for = now - self.last_activity;
        let hide = self.fullscreen
            && self.s.autohide_ui
            && !self.drawer_open
            && self.clock.state() == RunState::Running
            && idle_for > 2.6;
        self.chrome.set_target(if hide { 0.0 } else { 1.0 });
        moving |= self.chrome.step(dt, if hide { 2.4 } else { 9.0 });

        // El reloj se atenúa muy ligeramente cuando el panel está abierto.
        self.clock_alpha.set_target(1.0 - 0.25 * self.drawer.value);
        moving |= self.clock_alpha.step(dt, 8.0);
        moving
    }

    fn sync_side_effects(&mut self, ctx: &egui::Context, now: f64) {
        // Fin de la cuenta atrás.
        if self.clock.countdown.poll_finished() {
            self.finish_t = Some(now);
            self.pulse.snap(1.0);
            self.pulse.set_target(0.0);
            if self.s.sound {
                audio::play_chime(self.s.volume);
            }
        }
        if self.clock.countdown.state() != RunState::Finished {
            self.finish_t = None;
        }

        // Cursor oculto cuando la interfaz está oculta.
        let want_hidden = self.chrome.value < 0.03 && self.chrome.target < 0.5;
        if want_hidden != self.cursor_hidden {
            self.cursor_hidden = want_hidden;
            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(!want_hidden));
        }

        // Pantalla activa mientras corre.
        let awake = self.s.keep_awake && self.clock.any_running();
        if awake != self.awake {
            self.awake = awake;
            power::keep_awake(awake);
        }

        // Título de la ventana (útil en la barra de tareas).
        let title = if self.clock.any_running() || self.clock.state() == RunState::Paused {
            let d = self.clock.display();
            let (h, m, s, _) = split_hmsc(round_display(d, self.clock.mode, false));
            let t = if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") };
            format!("{t} · Tcron")
        } else {
            "Tcron".to_owned()
        };
        if title != self.last_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }

        // Guardado diferido de preferencias.
        if self.s != self.saved {
            match self.dirty_at {
                None => self.dirty_at = Some(now),
                Some(t) if now - t > 1.0 => {
                    self.s.save();
                    self.saved = self.s.clone();
                    self.dirty_at = None;
                }
                _ => {}
            }
        }
    }

    fn metrics_for(&mut self, p: &Painter, weight: usize) -> Metrics {
        if let Some(m) = self.metrics[weight] {
            return m;
        }
        let font = clock_font(weight, 100.0);
        let mut cell: f32 = 0.0;
        for d in 0..10 {
            let g = p.layout_no_wrap(d.to_string(), font.clone(), Color32::WHITE);
            cell = cell.max(g.size().x);
        }
        let g0 = p.layout_no_wrap("0".into(), font, Color32::WHITE);
        let b = g0.mesh_bounds;
        let m = Metrics { cell_em: cell / 100.0, ink_mid_em: b.center().y / 100.0, ink_h_em: b.height() / 100.0 };
        self.metrics[weight] = Some(m);
        m
    }

    // ───────────────────────────── Pintado ─────────────────────────────

    fn skin(&self) -> Skin {
        let fg_dark = [0.965, 0.96, 0.98];
        let fg_light = [0.14, 0.11, 0.09];
        Skin {
            fg: mix_rgb(fg_dark, fg_light, self.light.value),
            accent: self.pal[2].get(),
            bg: mix_rgb(self.pal[0].get(), [0.0; 3], self.black_mix.value),
            light: self.light.value,
        }
    }

    fn paint_background(&self, ui: &Ui, rect: Rect) {
        let c = |i: usize| self.pal[i].get();
        let params = BgParams {
            c0: c(0),
            c1: c(1),
            c2: c(2),
            style_a: self.style_a as f32,
            style_b: self.style_b as f32,
            mix: self.style_mix.value,
            time: self.anim_t,
            light: self.light.value,
            vignette: self.s.vignette,
            grain: self.s.grain,
            brightness: self.s.brightness,
            pulse: self.pulse.value,
        };
        match &self.gl_bg {
            Some(gl_bg) => {
                let gl_bg = gl_bg.clone();
                let cb = egui_glow::CallbackFn::new(move |info, painter| {
                    let v = info.viewport_in_pixels();
                    gl_bg.paint(
                        painter.gl(),
                        [v.left_px as f32, v.from_bottom_px as f32],
                        [v.width_px as f32, v.height_px as f32],
                        &params,
                    );
                });
                ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(cb) });
            }
            None => {
                ui.painter().rect_filled(rect, 0.0, rgb_to_color32(mix_rgb(c(0), c(1), 0.25)));
            }
        }
    }

    fn paint_halo(&self, p: &Sink, center: Pos2, radius: f32, skin: &Skin) {
        if self.s.halo < 0.01 {
            return;
        }
        let a = self.s.halo * if skin.light > 0.5 { 0.20 } else { 0.26 } * self.clock_alpha.value;
        let rings: [(f32, f32); 5] = [(0.0, 1.0), (0.25, 0.62), (0.5, 0.28), (0.75, 0.08), (1.0, 0.0)];
        let n = 48;
        let mut mesh = Mesh::default();
        mesh.colored_vertex(center, skin.accent(a * rings[0].1));
        for (ri, (r, al)) in rings.iter().enumerate().skip(1) {
            for i in 0..=n {
                let t = i as f32 / n as f32 * std::f32::consts::TAU;
                mesh.colored_vertex(
                    center + vec2(t.cos() * radius * r, t.sin() * radius * r * 0.55),
                    skin.accent(a * al),
                );
            }
            let ring_start = 1 + (ri as u32 - 1) * (n + 1);
            for i in 0..n {
                if ri == 1 {
                    mesh.add_triangle(0, ring_start + i, ring_start + i + 1);
                } else {
                    let prev = ring_start - (n + 1);
                    mesh.add_triangle(prev + i, ring_start + i, ring_start + i + 1);
                    mesh.add_triangle(prev + i, ring_start + i + 1, prev + i + 1);
                }
            }
        }
        p.add(Shape::mesh(mesh));
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_digit(
        &mut self,
        p: &Sink,
        idx: usize,
        val: u8,
        cx: f32,
        y_mid: f32,
        size: f32,
        m: &Metrics,
        color: Color32,
        now: f64,
        dir: f32,
        animating: &mut bool,
    ) {
        let weight = self.s.weight;
        let mode = self.s.digit_anim;
        let st = &mut self.digits[idx];
        if !st.init {
            *st = Digit { cur: val, prev: val, t0: -100.0, init: true };
        }
        if st.cur != val {
            st.prev = st.cur;
            st.cur = val;
            st.t0 = now;
        }
        let (cur, prev, t0) = (st.cur, st.prev, st.t0);
        let prog = if mode == DigitAnim::None { 1.0 } else { ((now - t0) / DIGIT_ANIM_SECS).clamp(0.0, 1.0) as f32 };
        let font = clock_font(weight, size);
        let top = y_mid - m.ink_mid_em * size;
        let glyph = |ch: u8, dy: f32, a: f32| {
            if a <= 0.004 {
                return;
            }
            let g = p.layout_no_wrap(((b'0' + ch) as char).to_string(), font.clone(), Color32::PLACEHOLDER);
            p.galley(pos2(cx - g.size().x * 0.5, top + dy), g, color.gamma_multiply(a));
        };
        if prog >= 1.0 {
            glyph(cur, 0.0, 1.0);
            return;
        }
        *animating = true;
        match mode {
            DigitAnim::Slide => {
                let e = ease_out_quint(prog);
                let dist = 0.30 * size * dir;
                glyph(prev, -dist * e, 1.0 - smoothstep(0.0, 0.38, prog));
                glyph(cur, dist * (1.0 - e), smoothstep(0.12, 0.7, prog));
            }
            _ => {
                let e = ease_in_out_cubic(prog);
                glyph(prev, 0.0, 1.0 - e);
                glyph(cur, 0.0, e);
            }
        }
    }

    fn draw_pair(
        &mut self,
        p: &Sink,
        first_idx: usize,
        value: u32,
        left: f32,
        cell_w: f32,
        y_mid: f32,
        size: f32,
        m: &Metrics,
        color: Color32,
        now: f64,
        dir: f32,
        animating: &mut bool,
    ) {
        for k in 0..2 {
            let digit = if k == 0 { value / 10 } else { value % 10 } as u8;
            self.draw_digit(p, first_idx + k, digit, left + cell_w * (k as f32 + 0.5), y_mid, size, m, color, now, dir, animating);
        }
    }

    fn dots(&self, p: &Sink, x: f32, y_mid: f32, size: f32, color: Color32) {
        let r = (size * 0.034).max(1.5);
        for dy in [-0.17f32, 0.17] {
            p.circle_filled(pos2(x, y_mid + dy * size), r, color);
        }
    }

    fn paint_clock(&mut self, ui: &Ui, area: Rect, now: f64, dt: f32, animating: &mut bool) -> ClockGeom {
        let p = Sink::new(ui.painter());
        let weight = self.s.weight;
        let m = self.metrics_for(p.painter(), weight);
        let skin = self.skin();

        let display = self.clock.display();
        let show_centis = self.s.show_centis;
        let shown = round_display(display, self.clock.mode, show_centis);
        let (h, mi, s, c) = split_hmsc(shown);
        let hv = self.hours_vis.value;
        let cv = self.centis_vis.value;

        // Tamaño: calculado para la configuración más ancha posible, así no cambia cuando
        // aparecen las horas o las centésimas (solo se desplaza el conjunto).
        let cell = m.cell_em;
        let full_em = (2.0 * cell + SEP_EM) * (self.s.always_hours || self.hours_vis.target > 0.5) as u32 as f32
            + 4.0 * cell
            + SEP_EM
            + if show_centis { CENTI_SCALE * (0.42 + 2.0 * cell) } else { 0.0 };
        let max_by_w = area.width() * 0.94 / full_em.max(0.1);
        let max_by_h = area.height() * 0.5 / m.ink_h_em.max(0.1) * 0.62;
        let target = (max_by_w.min(max_by_h) * self.s.clock_scale).clamp(28.0, 640.0);
        self.size_s.set_target(target);
        if self.size_s.value <= 0.0 {
            self.size_s.snap(target);
        }
        *animating |= self.size_s.step(dt, 9.0);
        // Visual size is continuous; layout uses a size quantized to 8 px (bounded glyph
        // atlas) and the residual is applied as a GPU-side scale around the clock's center.
        let vsize = self.size_s.value;
        let size = (vsize / 8.0).round().max(2.0) * 8.0;
        let k = vsize / size;

        let cell_w = cell * size;
        let sep_w = SEP_EM * size;
        let w_h = hv * (2.0 * cell_w + sep_w);
        let w_main = 4.0 * cell_w + sep_w;
        let cs = CENTI_SCALE * size;
        let w_c = cv * (0.42 * cs + 2.0 * cell * cs);
        let total_w = w_h + w_main + w_c;

        let yc = area.center().y - size * 0.03;
        let cx = area.center().x;
        let mut x = (cx - total_w * 0.5).round();
        let left = x;

        // Color del texto (con respiración al terminar la cuenta atrás).
        let mut alpha = self.clock_alpha.value;
        if let Some(t0) = self.finish_t {
            let age = now - t0;
            if age < 24.0 {
                let breathe = 0.5 + 0.5 * ((age * 2.4).sin() as f32);
                alpha *= lerp(1.0, 0.45 + 0.55 * breathe, smoothstep(0.0, 1.2, age as f32));
                *animating = true;
            }
        }
        let base = rgb_to_color32(self.text_rgb.get()).gamma_multiply(alpha);

        // Halo suave detrás del reloj.
        self.paint_halo(&p, pos2(cx, yc), total_w.max(size * 3.0) * 0.8, &skin);

        // Marea de anillos al terminar.
        if let Some(t0) = self.finish_t {
            for k in 0..3 {
                let age = ((now - t0) as f32 - 0.28 * k as f32) / 2.4;
                if (0.0..1.0).contains(&age) {
                    let e = ease_out_cubic(age);
                    p.circle_stroke(
                        pos2(cx, yc),
                        size * (0.9 + 2.8 * e),
                        Stroke::new(2.0, skin.accent((1.0 - age).powi(2) * 0.35)),
                    );
                    *animating = true;
                }
            }
        }

        let dir = if self.clock.mode == Mode::Countdown { -1.0 } else { 1.0 };
        let dot_alpha = {
            // Los puntos "respiran" en sincronía con el cambio de segundo (sin repintados extra).
            let st = &self.digits[5];
            let ph = if st.init { ((now - st.t0) / DIGIT_ANIM_SECS).clamp(0.0, 1.0) as f32 } else { 1.0 };
            1.0 - 0.55 * (ph * std::f32::consts::PI).sin()
        };
        let dot_color = base.gamma_multiply(0.85 * dot_alpha);

        let mut groups = [(0.0, 0.0); 3];

        // Horas
        if hv > 0.004 {
            let hc = base.gamma_multiply(hv);
            let x0 = x;
            self.draw_pair(&p, 0, h.min(99), x, cell_w, yc, size, &m, hc, now, dir, animating);
            groups[0] = (x0, x0 + 2.0 * cell_w);
            self.dots(&p, x + 2.0 * cell_w + sep_w * 0.5, yc, size, dot_color.gamma_multiply(hv));
        } else {
            groups[0] = (x, x + 2.0 * cell_w);
        }
        x += w_h;
        // Minutos
        groups[1] = (x, x + 2.0 * cell_w);
        self.draw_pair(&p, 2, mi, x, cell_w, yc, size, &m, base, now, dir, animating);
        x += 2.0 * cell_w;
        self.dots(&p, x + sep_w * 0.5, yc, size, dot_color);
        x += sep_w;
        // Segundos
        groups[2] = (x, x + 2.0 * cell_w);
        self.draw_pair(&p, 4, s, x, cell_w, yc, size, &m, base, now, dir, animating);
        x += 2.0 * cell_w;

        // Centésimas (sin animación de rodillo: cambian demasiado rápido).
        if cv > 0.004 {
            let cc = base.gamma_multiply(0.62 * cv);
            let font = clock_font(weight, cs);
            // Alineadas con la línea base del reloj principal.
            let base_y = yc + m.ink_h_em * size * 0.5;
            let small_mid = base_y - m.ink_h_em * cs * 0.5;
            p.circle_filled(pos2(x + 0.21 * cs, base_y - cs * 0.04), (cs * 0.045).max(1.4), cc);
            let top = small_mid - m.ink_mid_em * cs;
            let mut dx = x + 0.42 * cs;
            for d in [c / 10, c % 10] {
                let g = p.layout_no_wrap(d.to_string(), font.clone(), Color32::PLACEHOLDER);
                p.galley(pos2(dx + cell * cs * 0.5 - g.size().x * 0.5, top), g, cc);
                dx += cell * cs;
            }
        }
        let pivot = pos2(cx, yc);
        p.flush(TSTransform::new(pivot.to_vec2() * (1.0 - k), k));
        let sx = |x: f32| cx + (x - cx) * k;
        let groups = groups.map(|(a, b)| (sx(a), sx(b)));
        ClockGeom { size: vsize, left: sx(left), right: sx(left + total_w), yc, groups }
    }
}

fn palette_of(s: &Settings) -> Palette {
    if s.palette == CUSTOM { theme::custom_palette(s.custom_hue, s.custom_sat) } else { PALETTES[s.palette] }
}

fn text_target(s: &Settings, pal: &Palette) -> [f32; 3] {
    text_target_smooth(s, pal, if pal.light { 1.0 } else { 0.0 }, pal.c2)
}

fn text_target_smooth(s: &Settings, _pal: &Palette, light: f32, accent: [f32; 3]) -> [f32; 3] {
    let fg = mix_rgb([0.965, 0.96, 0.98], [0.14, 0.11, 0.09], light);
    match s.text_tone {
        TextTone::Auto => fg,
        TextTone::Accent => mix_rgb(accent, fg, 0.12),
        TextTone::Soft => mix_rgb(fg, mix_rgb([0.5, 0.5, 0.55], [0.5, 0.5, 0.5], light), 0.38),
    }
}

/// Qué tiempo se enseña: la cuenta atrás sin centésimas redondea hacia arriba (00:00 solo al terminar).
fn round_display(d: Duration, mode: Mode, centis: bool) -> Duration {
    if mode == Mode::Countdown && !centis {
        let ms = d.as_millis() as u64;
        Duration::from_millis(ms.div_ceil(1000) * 1000)
    } else {
        d
    }
}

// ───────────────────────────── Interfaz ─────────────────────────────

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05);
        let rect = ui.max_rect();

        if self.first_frame {
            self.first_frame = false;
            self.last_activity = now;
        }
        self.fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        self.win_w = rect.width();

        // Actividad del usuario (para ocultar la interfaz en pantalla completa).
        let active = ctx.input(|i| {
            i.pointer.delta().length_sq() > 0.0
                || i.pointer.any_pressed()
                || i.smooth_scroll_delta != egui::Vec2::ZERO
                || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        if active {
            self.last_activity = now;
        }

        self.handle_keys(&ctx);
        self.sync_side_effects(&ctx, now);
        let mut animating = self.step_animations(dt, now);

        // Fondo (lo primero: queda detrás de todo) y zona de clic del fondo.
        self.paint_background(ui, rect);
        let bg_resp = ui.interact(rect, Id::unique("bg"), Sense::click());
        if bg_resp.double_clicked() {
            self.set_fullscreen(&ctx, !self.fullscreen);
        } else if bg_resp.clicked() && self.drawer_open {
            self.drawer_open = false;
        }

        self.window_frame_interaction(ui, rect, !self.fullscreen);

        let skin = self.skin();
        let chrome = self.chrome.value;
        let narrow = rect.width() < 780.0;

        // Zona del reloj: deja hueco arriba (barra), abajo (controles) y a la derecha (vueltas).
        let laps_w = if narrow { 0.0 } else { (rect.width() * 0.26).clamp(220.0, 270.0) + 28.0 };
        let reserve_right = laps_w * self.laps_vis.value + self.drawer_shift(rect);
        let top = rect.top() + 96.0;
        let bottom = (rect.bottom() - 150.0).max(top + 120.0);
        let clock_area = Rect::from_min_max(pos2(rect.left() + 20.0, top), pos2(rect.right() - 20.0 - reserve_right, bottom));
        let geom = self.paint_clock(ui, clock_area, now, dt, &mut animating);

        self.paint_under_clock(ui, &geom, &skin, now, chrome, &mut animating);
        if chrome > 0.01 {
            let mut p = ui.painter().clone();
            p.set_opacity(chrome);
            self.paint_top_bar(ui, &p, rect, &skin);
            self.paint_controls(ui, &p, rect, &skin);
            if !narrow {
                self.paint_laps_panel(ui, &p, rect, &skin);
            }
        }
        if self.drawer.value > 0.004 {
            self.paint_drawer(ui, rect, &skin, now);
        }
        self.resize_handles(ui, rect);

        // ── Planificación del siguiente frame ──
        let style_anim = self.style_a >= FULL_RATE_FROM || self.style_b >= FULL_RATE_FROM;
        let bg_animating = style_anim && self.speed.value > 0.001;
        // El degradado deriva tan despacio que 15 fps bastan (ahorra GPU/CPU).
        let slow_drift = !style_anim
            && (!style_is_static(self.style_a) || !style_is_static(self.style_b))
            && self.speed.value > 0.001;
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let running = self.clock.any_running();
        let fast_clock = running && self.s.show_centis && self.clock.state() == RunState::Running;
        let continuous = animating || bg_animating || fast_clock || self.hold.is_some() || self.pulse.value > 0.001;
        if continuous {
            // Sin foco siempre 30 fps; con foco, según la preferencia.
            let cap = if !focused { 0 } else { self.s.fps_mode };
            match cap {
                0 => ctx.request_repaint_after(Duration::from_micros(33_333)),
                1 => ctx.request_repaint_after(Duration::from_micros(16_667)),
                _ => ctx.request_repaint(),
            }
        } else if slow_drift {
            ctx.request_repaint_after(Duration::from_millis(66));
        } else if running {
            ctx.request_repaint_after(Duration::from_millis(self.ms_until_tick() + 3));
        } else if self.chrome.target > 0.5 && self.s.autohide_ui && self.fullscreen {
            // nada: el estado de ocultar solo aplica si corre
        }
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        if self.s != self.saved {
            self.s.save();
        }
        power::keep_awake(false);
        if let (Some(gl), Some(bg)) = (gl, &self.gl_bg) {
            bg.destroy(gl);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let c = if self.s.style == STYLE_BLACK { [0.0; 3] } else { self.pal[0].get() };
        [c[0], c[1], c[2], 1.0]
    }
}

impl App {
    /// Cuánto se desplaza el contenido a la izquierda para dejar sitio al panel de ajustes.
    fn drawer_shift(&self, rect: Rect) -> f32 {
        if rect.width() >= 900.0 { (DRAWER_W + 16.0) * ease_out_cubic(self.drawer.value) } else { 0.0 }
    }

    fn ms_until_tick(&self) -> u64 {
        let mut best = 1000u64;
        let sw = self.clock.stopwatch.elapsed().as_millis() as u64;
        if self.clock.stopwatch.state() == RunState::Running {
            best = best.min(1000 - sw % 1000);
        }
        if self.clock.countdown.state() == RunState::Running {
            let rem = self.clock.countdown.remaining().as_millis() as u64;
            best = best.min(if rem == 0 { 1 } else { (rem - 1) % 1000 + 1 });
        }
        best.max(1)
    }

    fn paint_under_clock(&mut self, ui: &Ui, g: &ClockGeom, skin: &Skin, now: f64, chrome: f32, animating: &mut bool) {
        let p = ui.painter().clone();
        let ink_h = self.metrics[self.s.weight].map_or(0.72, |m| m.ink_h_em) * g.size;
        let width = (g.right - g.left).max(120.0);
        let cx = (g.left + g.right) * 0.5;
        let line_y = g.yc + ink_h * 0.5 + (g.size * 0.17).max(18.0);

        // Línea de progreso.
        if self.s.show_progress {
            let state = self.clock.state();
            let vis = match state {
                RunState::Idle => 0.35,
                _ => 1.0,
            };
            let track = Rect::from_min_max(pos2(cx - width * 0.5, line_y - 1.5), pos2(cx + width * 0.5, line_y + 1.5));
            let rad = CornerRadius::from(2.0);
            p.rect_filled(track, rad, skin.fg(0.10 * vis * self.clock_alpha.value));
            let w = (width * self.progress.value).max(0.0);
            if w > 0.5 {
                let fill = Rect::from_min_max(track.min, pos2(track.left() + w, track.bottom()));
                p.rect_filled(fill, rad, skin.accent(0.9 * vis * self.clock_alpha.value));
                // pequeño brillo en la punta
                p.circle_filled(pos2(fill.right(), line_y), 3.2, skin.accent(0.9 * vis * self.clock_alpha.value));
                p.circle_filled(pos2(fill.right(), line_y), 8.0, skin.accent(0.16 * vis * self.clock_alpha.value));
            }
        }

        // Etiqueta de estado.
        let label = match (self.clock.mode, self.clock.state()) {
            (_, RunState::Running) => "EN MARCHA",
            (_, RunState::Paused) => "EN PAUSA",
            (Mode::Countdown, RunState::Finished) => "¡TIEMPO!",
            (Mode::Countdown, RunState::Idle) => "",
            (_, _) => "LISTO",
        };
        self.label.set(label, now);
        let k = ((now - self.label.t0) / 0.45).clamp(0.0, 1.0) as f32;
        if k < 1.0 {
            *animating = true;
        }
        let ease = ease_out_cubic(k);
        let ly = line_y + 30.0;
        let font = ui_font_m(12.0);
        let spaced = |s: &str| -> String { s.chars().flat_map(|c| [c, '\u{200A}', '\u{200A}']).collect() };
        if !self.label.prev.is_empty() && k < 1.0 {
            p.text(pos2(cx, ly - 6.0 * ease), Align2::CENTER_CENTER, spaced(&self.label.prev), font.clone(), skin.fg(0.5 * (1.0 - ease)));
        }
        if !self.label.cur.is_empty() {
            p.text(pos2(cx, ly + 6.0 * (1.0 - ease)), Align2::CENTER_CENTER, spaced(&self.label.cur), font, skin.fg(0.5 * ease));
        }

        // Editor de la cuenta atrás: chevrones + atajos de tiempo.
        let pv = self.presets_vis.value;
        if pv > 0.01 {
            let mut pp = p.clone();
            pp.set_opacity(pv * chrome.max(0.0));
            let r = (g.size * 0.085).clamp(13.0, 24.0);
            let dy = ink_h * 0.5 + r + (g.size * 0.05).max(8.0);
            for (gi, (x0, x1)) in g.groups.iter().enumerate() {
                let gx = (x0 + x1) * 0.5;
                for (dir, icon, sign) in [(-1.0f32, Icon::ChevUp, 1i64), (1.0, Icon::ChevDown, -1)] {
                    let id = Id::unique(("cd-adj", gi, sign));
                    let resp = icon_circle(ui, &pp, skin, id, pos2(gx, g.yc + dir * dy), r, icon, chrome > 0.5);
                    if self.pressed_step(&resp, now) {
                        self.adjust_group(gi, sign);
                    }
                }
                // Rueda del ratón sobre el grupo.
                let area = Rect::from_min_max(pos2(*x0, g.yc - dy), pos2(*x1, g.yc + dy));
                if ui.rect_contains_pointer(area) {
                    let scroll: f32 = ui.input(|i| {
                        i.events
                            .iter()
                            .map(|e| match e {
                                egui::Event::MouseWheel { delta, .. } => delta.y,
                                _ => 0.0,
                            })
                            .sum()
                    });
                    if scroll.abs() > 0.5 {
                        self.adjust_group(gi, if scroll > 0.0 { 1 } else { -1 });
                    }
                }
            }

            // Atajos de tiempo.
            let font = ui_font(13.0);
            let items: Vec<String> = PRESETS_MIN.iter().map(|m| if *m >= 60 && m % 60 == 0 { format!("{} h", m / 60) } else { format!("{m} min") }).collect();
            let widths: Vec<f32> = items.iter().map(|t| p.layout_no_wrap(t.clone(), font.clone(), Color32::WHITE).size().x + 28.0).collect();
            let gap = 8.0;
            let total: f32 = widths.iter().sum::<f32>() + gap * (items.len() as f32 - 1.0);
            let avail = (g.right - g.left).max(total).max(360.0);
            let mut x = cx - total.min(avail) * 0.5;
            let y = ly + 34.0;
            let cur = self.clock.countdown.total().as_secs();
            for (i, t) in items.iter().enumerate() {
                let rect = Rect::from_min_size(pos2(x, y - 15.0 + 8.0 * (1.0 - pv)), vec2(widths[i], 30.0));
                if chip(ui, &pp, skin, Id::unique(("preset", i)), rect, t, cur == PRESETS_MIN[i] * 60, font.clone()).clicked() {
                    self.set_countdown_secs(PRESETS_MIN[i] * 60);
                }
                x += widths[i] + gap;
            }
        }
    }

    /// Botones de ventana estilo macOS: cerrar (rojo), minimizar (amarillo), pantalla completa (verde).
    fn paint_traffic_lights(&mut self, ui: &Ui, p: &Painter, rect: Rect, y: f32) {
        let ctx = ui.ctx().clone();
        let (r, gap) = (6.5f32, 20.0f32);
        let x0 = rect.left() + 26.0 + r;
        let group = Rect::from_min_max(pos2(x0 - r - 6.0, y - r - 6.0), pos2(x0 + 2.0 * gap + r + 6.0, y + r + 6.0));
        let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|pos| group.contains(pos));
        let glyph = hover_anim(ui, Id::unique("tl-glyph"), over, 0.14);
        let kinds = [([255u8, 95, 87], 0usize), ([254, 188, 46], 1), ([40, 200, 64], 2)];
        for (i, (rgb, kind)) in kinds.into_iter().enumerate() {
            let c = pos2(x0 + gap * i as f32, y);
            let resp = ui.interact(Rect::from_center_size(c, vec2(r * 2.0 + 6.0, r * 2.0 + 6.0)), Id::unique(("tl", kind)), Sense::click());
            let down = hover_anim(ui, Id::unique(("tl-dn", kind)), resp.is_pointer_button_down_on(), 0.08);
            let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            let fill = col.gamma_multiply(1.0 - 0.18 * down);
            p.circle_filled(c, r, fill.gamma_multiply(p.opacity()));
            p.circle_stroke(c, r - 0.25, Stroke::new(0.8, Color32::from_black_alpha((55.0 * p.opacity()) as u8)));
            let ink = Color32::from_black_alpha((150.0 * glyph * p.opacity()) as u8);
            let st = Stroke::new(1.25, ink);
            match kind {
                0 => {
                    p.line_segment([pos2(c.x - 2.4, c.y - 2.4), pos2(c.x + 2.4, c.y + 2.4)], st);
                    p.line_segment([pos2(c.x - 2.4, c.y + 2.4), pos2(c.x + 2.4, c.y - 2.4)], st);
                }
                1 => {
                    p.line_segment([pos2(c.x - 3.0, c.y), pos2(c.x + 3.0, c.y)], st);
                }
                _ => {
                    // Dos triángulos enfrentados, como el botón de pantalla completa de macOS.
                    let up = vec![pos2(c.x - 2.8, c.y + 0.6), pos2(c.x - 2.8, c.y - 2.8), pos2(c.x + 0.6, c.y - 2.8)];
                    let dn = vec![pos2(c.x + 2.8, c.y - 0.6), pos2(c.x + 2.8, c.y + 2.8), pos2(c.x - 0.6, c.y + 2.8)];
                    p.add(Shape::convex_polygon(up, ink, Stroke::NONE));
                    p.add(Shape::convex_polygon(dn, ink, Stroke::NONE));
                }
            }
            if resp.clicked() {
                match kind {
                    0 => ctx.send_viewport_cmd(ViewportCommand::Close),
                    1 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    _ => self.set_fullscreen(&ctx, !self.fullscreen),
                }
            }
        }
    }

    /// Arrastrar la ventana desde la barra superior (doble clic: maximizar) y redimensionar por los bordes.
    fn window_frame_interaction(&mut self, ui: &Ui, rect: Rect, bar: bool) {
        use egui::PointerButton;
        let ctx = ui.ctx().clone();
        if bar {
            let strip = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 92.0));
            let tb = ui.interact(strip, Id::unique("titlebar"), Sense::click_and_drag());
            if tb.drag_started_by(PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if tb.double_clicked() {
                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
            }
            if tb.clicked() && self.drawer_open {
                self.drawer_open = false;
            }
        }
    }

    /// Zonas de redimensionado en los bordes (la ventana no tiene marco del sistema).
    fn resize_handles(&mut self, ui: &Ui, rect: Rect) {
        use egui::{CursorIcon, PointerButton, ResizeDirection as D};
        let ctx = ui.ctx().clone();
        if self.fullscreen || ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let (e, c) = (5.0, 12.0);
        let zones = [
            (Rect::from_min_max(pos2(rect.left() + c, rect.top()), pos2(rect.right() - c, rect.top() + e)), D::North, CursorIcon::ResizeVertical),
            (Rect::from_min_max(pos2(rect.left() + c, rect.bottom() - e), pos2(rect.right() - c, rect.bottom())), D::South, CursorIcon::ResizeVertical),
            (Rect::from_min_max(pos2(rect.left(), rect.top() + c), pos2(rect.left() + e, rect.bottom() - c)), D::West, CursorIcon::ResizeHorizontal),
            (Rect::from_min_max(pos2(rect.right() - e, rect.top() + c), pos2(rect.right(), rect.bottom() - c)), D::East, CursorIcon::ResizeHorizontal),
            (Rect::from_min_size(rect.left_top(), vec2(c, c)), D::NorthWest, CursorIcon::ResizeNwSe),
            (Rect::from_min_size(pos2(rect.right() - c, rect.top()), vec2(c, c)), D::NorthEast, CursorIcon::ResizeNeSw),
            (Rect::from_min_size(pos2(rect.left(), rect.bottom() - c), vec2(c, c)), D::SouthWest, CursorIcon::ResizeNeSw),
            (Rect::from_min_size(pos2(rect.right() - c, rect.bottom() - c), vec2(c, c)), D::SouthEast, CursorIcon::ResizeNwSe),
        ];
        for (i, (zone, dir, cursor)) in zones.into_iter().enumerate() {
            let resp = ui.interact(zone, Id::unique(("resize", i)), Sense::drag());
            if resp.hovered() || resp.dragged() {
                ctx.set_cursor_icon(cursor);
            }
            if resp.drag_started_by(PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }

    fn paint_top_bar(&mut self, ui: &Ui, p: &Painter, rect: Rect, skin: &Skin) {
        let y = rect.top() + 46.0;
        self.paint_traffic_lights(ui, p, rect, y);

        // Selector de modo con "pastilla" deslizante.
        let w = (rect.width() - 420.0).clamp(220.0, 304.0);
        let seg = Rect::from_center_size(pos2(rect.center().x, y), vec2(w, 42.0));
        let rad = CornerRadius::from(21.0);
        p.rect_filled(seg, rad, skin.fg(0.07));
        p.rect_stroke(seg, rad, Stroke::new(1.0, skin.fg(0.09)), StrokeKind::Inside);
        let half = (w - 8.0) * 0.5;
        let tx = lerp(seg.left() + 4.0, seg.left() + 4.0 + half, self.seg.value);
        let thumb = Rect::from_min_size(pos2(tx, seg.top() + 4.0), vec2(half, 34.0));
        p.rect_filled(thumb.translate(vec2(0.0, 1.5)), CornerRadius::from(17.0), Color32::from_black_alpha((26.0 * p.opacity()) as u8));
        p.rect_filled(thumb, CornerRadius::from(17.0), skin.fg(0.15));
        p.rect_stroke(thumb, CornerRadius::from(17.0), Stroke::new(1.0, skin.fg(0.12)), StrokeKind::Inside);
        for (i, (label, mode)) in [("Cronómetro", Mode::Stopwatch), ("Cuenta atrás", Mode::Countdown)].into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(seg.left() + 4.0 + half * i as f32, seg.top() + 4.0), vec2(half, 34.0));
            let resp = ui.interact(r, Id::unique(("mode", i)), Sense::click());
            let sel = if i == 0 { 1.0 - self.seg.value } else { self.seg.value };
            let hov = hover_anim(ui, Id::unique(("mode-h", i)), resp.hovered(), 0.15);
            p.text(r.center(), Align2::CENTER_CENTER, label, ui_font_m(13.5), skin.fg(0.50 + 0.50 * sel + 0.12 * hov * (1.0 - sel)));
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.set_mode(mode);
            }
        }

        // Botones de la derecha: ajustes y pantalla completa.
        let r = 21.0;
        let fs_c = pos2(rect.right() - 28.0 - r, y);
        let set_c = pos2(fs_c.x - r * 2.0 - 12.0, y);
        let fs_m = self.fs_morph.value;
        let resp = glass_circle(ui, p, skin, Id::unique("btn-fs"), fs_c, r, true, |p, c, col| draw_fullscreen_icon(p, c, r * 0.38, col, fs_m));
        if resp.clicked() {
            let ctx = ui.ctx().clone();
            self.set_fullscreen(&ctx, !self.fullscreen);
        }
        let open = self.drawer_open;
        let resp = glass_circle(ui, p, skin, Id::unique("btn-set"), set_c, r, true, |p, c, col| {
            draw_icon(p, if open { Icon::Close } else { Icon::Sliders }, c, r * 0.4, col)
        });
        if resp.clicked() {
            self.drawer_open = !self.drawer_open;
        }
    }

    fn paint_controls(&mut self, ui: &Ui, p: &Painter, rect: Rect, skin: &Skin) {
        let cy = (rect.bottom() - 74.0).max(rect.top() + 300.0);
        let cx = rect.center().x;
        let state = self.clock.state();
        let big = 38.0;
        let small = 25.0;
        let gap = 30.0;

        // Reiniciar (izquierda)
        let resp = icon_circle(ui, p, skin, Id::unique("btn-reset"), pos2(cx - big - small - gap, cy), small, Icon::Reset, state != RunState::Idle);
        if resp.clicked() {
            self.clock.reset();
        }

        // Play / pausa (centro)
        let id = Id::unique("btn-play");
        let center = pos2(cx, cy);
        let rr = Rect::from_center_size(center, vec2(big * 2.0, big * 2.0));
        let resp = ui.interact(rr, id, Sense::click());
        let hov = hover_anim(ui, id.with("h"), resp.hovered(), 0.18);
        let down = hover_anim(ui, id.with("d"), resp.is_pointer_button_down_on(), 0.10);
        let r = big * (1.0 + 0.045 * hov - 0.06 * down);
        // Resplandor
        p.circle_filled(center, r + 14.0 + 6.0 * hov, skin.accent(0.10 + 0.06 * hov));
        p.circle_filled(center, r + 6.0, skin.accent(0.12 + 0.06 * hov));
        p.circle_filled(center, r, skin.accent(1.0));
        p.circle_stroke(center, r - 0.5, Stroke::new(1.0, Color32::from_white_alpha((30.0 * p.opacity()) as u8)));
        let ico = skin.on_accent().gamma_multiply(p.opacity());
        if state == RunState::Finished {
            draw_icon(p, Icon::Reset, center, r * 0.36, ico);
        } else {
            draw_play_pause(p, center, r * 0.34, ico, self.pp.value);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            self.clock.toggle();
        }

        // Vuelta / +1 min (derecha)
        let pos = pos2(cx + big + small + gap, cy);
        match self.clock.mode {
            Mode::Stopwatch => {
                let resp = icon_circle(ui, p, skin, Id::unique("btn-lap"), pos, small, Icon::Lap, state == RunState::Running);
                if resp.clicked() {
                    self.clock.stopwatch.lap();
                }
            }
            Mode::Countdown => {
                let resp = glass_circle(ui, p, skin, Id::unique("btn-add"), pos, small, true, |p, c, col| {
                    p.text(c, Align2::CENTER_CENTER, "+1'", ui_font_m(15.0), col);
                });
                if resp.clicked() {
                    self.clock.countdown.add(Duration::from_secs(60));
                    self.s.countdown_secs = self.clock.countdown.total().as_secs();
                }
            }
        }
    }

    fn paint_laps_panel(&mut self, ui: &mut Ui, p: &Painter, rect: Rect, skin: &Skin) {
        let v = self.laps_vis.value;
        if v < 0.01 {
            return;
        }
        let w = (rect.width() * 0.26).clamp(220.0, 270.0);
        let top = rect.top() + 110.0;
        let bottom = (rect.bottom() - 150.0).max(top + 160.0);
        let x = rect.right() - 28.0 - w + 34.0 * (1.0 - ease_out_cubic(v)) - self.drawer_shift(rect);
        let card = Rect::from_min_max(pos2(x, top), pos2(x + w, bottom));
        let mut p = p.clone();
        p.set_opacity(p.opacity() * v);
        let rad = CornerRadius::from(22.0);
        p.rect_filled(card, rad, skin.fg(0.05));
        p.rect_stroke(card, rad, Stroke::new(1.0, skin.fg(0.09)), StrokeKind::Inside);
        let laps = &self.clock.stopwatch.laps;
        p.text(pos2(card.left() + 22.0, card.top() + 26.0), Align2::LEFT_CENTER, "Vueltas", ui_font_m(14.0), skin.fg(0.9));
        p.text(pos2(card.right() - 22.0, card.top() + 26.0), Align2::RIGHT_CENTER, format!("{}", laps.len()), ui_font(13.0), skin.fg(0.5));

        let best = laps.iter().map(|l| l.split).min();
        let worst = laps.iter().map(|l| l.split).max();
        let inner = Rect::from_min_max(pos2(card.left() + 8.0, card.top() + 52.0), pos2(card.right() - 8.0, card.bottom() - 10.0));
        let opacity = p.opacity();
        let sk = *skin;
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ui.set_opacity(opacity);
            egui::ScrollArea::vertical().id_salt("laps-scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, lap) in laps.iter().enumerate().rev() {
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                    let pr = ui.painter();
                    if i + 1 != laps.len() {
                        pr.line_segment([pos2(row.left() + 14.0, row.top()), pos2(row.right() - 14.0, row.top())], Stroke::new(1.0, sk.fg(0.06)));
                    }
                    let mark = if laps.len() > 1 && Some(lap.split) == best {
                        sk.accent(1.0)
                    } else if laps.len() > 2 && Some(lap.split) == worst {
                        sk.fg(0.38)
                    } else {
                        sk.fg(0.9)
                    };
                    pr.text(pos2(row.left() + 14.0, row.center().y), Align2::LEFT_CENTER, format!("{:02}", i + 1), ui_font(12.5), sk.fg(0.42));
                    pr.text(pos2(row.left() + 48.0, row.center().y), Align2::LEFT_CENTER, format_compact(lap.split), ui_font_m(14.5), mark);
                    pr.text(pos2(row.right() - 14.0, row.center().y), Align2::RIGHT_CENTER, format_compact(lap.total), ui_font(12.5), sk.fg(0.45));
                }
            });
        });
    }

    fn paint_drawer(&mut self, ui: &mut Ui, rect: Rect, skin: &Skin, _now: f64) {
        let v = self.drawer.value;
        let e = ease_out_cubic(v);
        let margin = 16.0;
        let w = DRAWER_W.min(rect.width() - 2.0 * margin);
        let x = lerp(rect.right() + 6.0, rect.right() - margin - w, e);
        let panel = Rect::from_min_max(pos2(x, rect.top() + margin), pos2(x + w, rect.bottom() - margin));
        let mut p = ui.painter().clone();
        p.set_opacity(smoothstep(0.0, 0.8, v));
        let rad = CornerRadius::from(26.0);
        // Sombra suave + cristal.
        for i in 0..6 {
            let grow = 4.0 + i as f32 * 5.0;
            p.rect_filled(panel.expand(grow).translate(vec2(0.0, 6.0)), CornerRadius::from(26.0 + grow), Color32::from_black_alpha(7));
        }
        let fill = mix_rgb(skin.bg, skin.fg, 0.04 + 0.06 * (1.0 - skin.light));
        p.rect_filled(panel, rad, rgb_to_color32(fill).gamma_multiply(0.93));
        p.rect_stroke(panel, rad, Stroke::new(1.0, skin.fg(0.12)), StrokeKind::Inside);

        // Cabecera.
        p.text(pos2(panel.left() + 24.0, panel.top() + 34.0), Align2::LEFT_CENTER, "Personalizar", ui_font_m(18.0), skin.fg(0.95));
        let close = icon_circle(ui, &p, skin, Id::unique("drawer-close"), pos2(panel.right() - 38.0, panel.top() + 34.0), 17.0, Icon::Close, v > 0.9);
        if close.clicked() {
            self.drawer_open = false;
        }

        let inner = Rect::from_min_max(pos2(panel.left() + 22.0, panel.top() + 66.0), pos2(panel.right() - 14.0, panel.bottom() - 16.0));
        let sk = *skin;
        let opacity = p.opacity();
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ui.set_opacity(opacity);
            ui.set_clip_rect(inner.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical().id_salt("drawer-scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(inner.width() - 12.0);
                self.drawer_content(ui, &sk);
            });
        });
    }

    fn drawer_content(&mut self, ui: &mut Ui, skin: &Skin) {
        ui.spacing_mut().item_spacing.y = 2.0;

        // ── Fondo ──
        section(ui, skin, "Fondo");
        if let Some(i) = chip_row(ui, skin, "style", STYLE_NAMES, self.s.style) {
            self.s.style = i;
        }

        // ── Tema ──
        section(ui, skin, "Colores");
        let cols = 6;
        let cell = ui.available_width() / cols as f32;
        let total = PALETTES.len() + 1;
        let rows = total.div_ceil(cols);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * 44.0 + 6.0), Sense::hover());
        let p = ui.painter().clone();
        for i in 0..total {
            let (r, c) = (i / cols, i % cols);
            let center = pos2(area.left() + cell * (c as f32 + 0.5), area.top() + 22.0 + r as f32 * 44.0);
            let pal = if i == CUSTOM { theme::custom_palette(self.s.custom_hue, self.s.custom_sat) } else { PALETTES[i] };
            let cols3 = if pal.light { [pal.c0, pal.c1, pal.c2] } else { [pal.c2, pal.c1, pal.c0] };
            let cols3 = if i == CUSTOM { [pal.c2, pal.c1, pal.c0] } else { cols3 };
            if swatch(ui, &p, skin, Id::unique(("pal", i)), center, 15.0, cols3, self.s.palette == i).clicked() {
                self.s.palette = i;
            }
        }
        let name = if self.s.palette == CUSTOM { "Personalizado" } else { PALETTES[self.s.palette].name };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, name, ui_font(12.5), skin.fg(0.55));
        if self.s.palette == CUSTOM {
            hue_slider(ui, skin, "hue", "Tono", &mut self.s.custom_hue);
            slider(ui, skin, "sat", "Intensidad", &mut self.s.custom_sat, (0.0, 1.0), |v| format!("{:.0}%", v * 100.0));
        }

        // ── Ambiente ──
        section(ui, skin, "Ambiente");
        slider(ui, skin, "speed", "Velocidad de la animación", &mut self.s.anim_speed, (0.0, 2.0), |v| format!("{:.0}%", v * 100.0));
        slider(ui, skin, "bright", "Brillo del fondo", &mut self.s.brightness, (0.4, 1.4), |v| format!("{:.0}%", v * 100.0));
        slider(ui, skin, "vig", "Viñeta", &mut self.s.vignette, (0.0, 1.0), |v| format!("{:.0}%", v * 100.0));
        slider(ui, skin, "grain", "Textura (grano)", &mut self.s.grain, (0.0, 1.0), |v| format!("{:.0}%", v * 100.0));

        // ── Reloj ──
        section(ui, skin, "Reloj");
        label(ui, skin, "Grosor de los números");
        if let Some(i) = chip_row(ui, skin, "weight", &WEIGHT_NAMES, self.s.weight) {
            self.s.weight = i;
        }
        ui.add_space(8.0);
        label(ui, skin, "Animación de los dígitos");
        let cur = match self.s.digit_anim {
            DigitAnim::Slide => 0,
            DigitAnim::Fade => 1,
            DigitAnim::None => 2,
        };
        if let Some(i) = chip_row(ui, skin, "danim", &["Deslizar", "Fundido", "Ninguna"], cur) {
            self.s.digit_anim = [DigitAnim::Slide, DigitAnim::Fade, DigitAnim::None][i];
        }
        ui.add_space(8.0);
        label(ui, skin, "Color del texto");
        let cur = match self.s.text_tone {
            TextTone::Auto => 0,
            TextTone::Accent => 1,
            TextTone::Soft => 2,
        };
        if let Some(i) = chip_row(ui, skin, "tone", &["Automático", "Acento", "Suave"], cur) {
            self.s.text_tone = [TextTone::Auto, TextTone::Accent, TextTone::Soft][i];
        }
        ui.add_space(4.0);
        slider(ui, skin, "scale", "Tamaño", &mut self.s.clock_scale, (0.5, 1.5), |v| format!("{:.0}%", v * 100.0));
        slider(ui, skin, "halo", "Resplandor", &mut self.s.halo, (0.0, 1.0), |v| format!("{:.0}%", v * 100.0));
        toggle(ui, skin, "centis", "Mostrar centésimas", &mut self.s.show_centis);
        toggle(ui, skin, "hours", "Mostrar siempre las horas", &mut self.s.always_hours);
        toggle(ui, skin, "progress", "Línea de progreso", &mut self.s.show_progress);

        // ── Sistema ──
        section(ui, skin, "Sistema");
        toggle(ui, skin, "sound", "Sonido al terminar", &mut self.s.sound);
        if self.s.sound {
            slider(ui, skin, "vol", "Volumen", &mut self.s.volume, (0.0, 1.0), |v| format!("{:.0}%", v * 100.0));
            let p = ui.painter().clone();
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let btn = Rect::from_min_size(r.left_top() + vec2(0.0, 2.0), vec2(120.0, 30.0));
            if chip(ui, &p, skin, Id::unique("test-sound"), btn, "Probar sonido", false, ui_font(12.5)).clicked() {
                audio::play_chime(self.s.volume);
            }
        }
        toggle(ui, skin, "autohide", "Autoocultar la interfaz", &mut self.s.autohide_ui);
        toggle(ui, skin, "awake", "Mantener la pantalla encendida", &mut self.s.keep_awake);
        ui.add_space(6.0);
        label(ui, skin, "Fluidez de las animaciones");
        if let Some(i) = chip_row(ui, skin, "fps", &["Ahorro · 30", "Equilibrada · 60", "Máxima"], self.s.fps_mode) {
            self.s.fps_mode = i;
        }

        // ── Atajos ──
        section(ui, skin, "Atajos");
        for (k, d) in [
            ("Espacio", "Iniciar / pausar"),
            ("R", "Reiniciar"),
            ("L", "Marcar vuelta"),
            ("F · F11", "Pantalla completa"),
            ("Esc", "Salir de pantalla completa"),
            ("M", "Cambiar de modo"),
            ("B", "Siguiente fondo"),
            ("T", "Siguiente color"),
            ("S", "Este panel"),
        ] {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, k, ui_font_m(12.5), skin.fg(0.85));
            ui.painter().text(pos2(r.left() + 84.0, r.center().y), Align2::LEFT_CENTER, d, ui_font(12.5), skin.fg(0.5));
        }

        ui.add_space(14.0);
        let p = ui.painter().clone();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        let btn = Rect::from_min_size(r.left_top() + vec2(0.0, 2.0), vec2(168.0, 32.0));
        if chip(ui, &p, skin, Id::unique("restore"), btn, "Restablecer ajustes", false, ui_font(12.5)).clicked() {
            let (mode, secs) = (self.s.mode, self.s.countdown_secs);
            self.s = Settings::default();
            self.s.mode = mode;
            self.s.countdown_secs = secs;
        }
        ui.add_space(24.0);
    }
}

fn label(ui: &mut Ui, skin: &Skin, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, text, ui_font(13.0), skin.fg(0.6));
}
