//! Utilidades de animación: suavizado exponencial independiente de los fps y curvas de easing.

use eframe::egui::Color32;

/// Valor que persigue un objetivo con un suavizado exponencial (crítico, sin rebote).
/// Es independiente de la tasa de refresco: `k` es la "rapidez" (≈ 1/constante de tiempo).
#[derive(Clone, Copy, Debug)]
pub struct Smooth {
    pub value: f32,
    pub target: f32,
}

impl Smooth {
    pub const fn new(v: f32) -> Self {
        Self { value: v, target: v }
    }

    /// Avanza `dt` segundos. Devuelve `true` mientras siga en movimiento.
    pub fn step(&mut self, dt: f32, k: f32) -> bool {
        let diff = self.target - self.value;
        if diff.abs() < 1e-4 {
            self.value = self.target;
            return false;
        }
        self.value += diff * (1.0 - (-dt * k).exp());
        true
    }

    pub fn set_target(&mut self, t: f32) {
        self.target = t;
    }

    pub fn snap(&mut self, v: f32) {
        self.value = v;
        self.target = v;
    }
}

/// Color RGB (0..1) con suavizado.
#[derive(Clone, Copy, Debug)]
pub struct SmoothRgb {
    pub v: [Smooth; 3],
}

impl SmoothRgb {
    pub fn new(c: [f32; 3]) -> Self {
        Self { v: [Smooth::new(c[0]), Smooth::new(c[1]), Smooth::new(c[2])] }
    }

    pub fn set_target(&mut self, c: [f32; 3]) {
        for i in 0..3 {
            self.v[i].set_target(c[i]);
        }
    }

    pub fn step(&mut self, dt: f32, k: f32) -> bool {
        let mut moving = false;
        for s in &mut self.v {
            moving |= s.step(dt, k);
        }
        moving
    }

    pub fn get(&self) -> [f32; 3] {
        [self.v[0].value, self.v[1].value, self.v[2].value]
    }
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn ease_out_quint(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(5)
}

#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

#[inline]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn rgb_to_color32(c: [f32; 3]) -> Color32 {
    Color32::from_rgb(
        (c[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        (c[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        (c[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
    )
}

pub fn mix_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

pub fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// HSV (h en grados 0..360, s,v 0..1) a RGB 0..1.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m]
}
