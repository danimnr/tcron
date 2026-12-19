//! Paletas de colores y estilos de fondo.

use crate::anim::hsv_to_rgb;

#[derive(Clone, Copy)]
pub struct Palette {
    pub name: &'static str,
    /// Color base (el más oscuro, o el más claro en temas claros).
    pub c0: [f32; 3],
    /// Color intermedio.
    pub c1: [f32; 3],
    /// Color de acento.
    pub c2: [f32; 3],
    pub light: bool,
}

const fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

pub const PALETTES: &[Palette] = &[
    Palette { name: "Medianoche", c0: rgb(7, 9, 22), c1: rgb(34, 30, 92), c2: rgb(129, 140, 248), light: false },
    Palette { name: "Ámbar", c0: rgb(26, 12, 5), c1: rgb(120, 50, 12), c2: rgb(255, 184, 28), light: false },
    Palette { name: "Bosque", c0: rgb(4, 15, 12), c1: rgb(7, 76, 58), c2: rgb(74, 222, 160), light: false },
    Palette { name: "Océano", c0: rgb(3, 11, 24), c1: rgb(8, 66, 118), c2: rgb(56, 189, 248), light: false },
    Palette { name: "Atardecer", c0: rgb(24, 8, 26), c1: rgb(136, 26, 74), c2: rgb(251, 146, 60), light: false },
    Palette { name: "Sakura", c0: rgb(30, 10, 22), c1: rgb(138, 24, 64), c2: rgb(251, 170, 200), light: false },
    Palette { name: "Aurora", c0: rgb(9, 5, 24), c1: rgb(72, 30, 150), c2: rgb(64, 224, 180), light: false },
    Palette { name: "Grafito", c0: rgb(13, 13, 15), c1: rgb(40, 40, 47), c2: rgb(170, 170, 182), light: false },
    Palette { name: "Obsidiana", c0: rgb(0, 0, 0), c1: rgb(16, 16, 18), c2: rgb(235, 235, 240), light: false },
    Palette { name: "Papel", c0: rgb(246, 241, 232), c1: rgb(234, 220, 198), c2: rgb(214, 112, 20), light: true },
    Palette { name: "Cielo", c0: rgb(238, 245, 252), c1: rgb(196, 222, 244), c2: rgb(40, 110, 230), light: true },
];

/// Índice "virtual" de la paleta personalizada.
pub const CUSTOM: usize = PALETTES.len();

/// Paleta derivada de un tono y una intensidad (para el tema personalizado).
pub fn custom_palette(hue: f32, sat: f32) -> Palette {
    Palette {
        name: "Personalizado",
        c0: hsv_to_rgb(hue, 0.55 + 0.35 * sat, 0.07 + 0.03 * sat),
        c1: hsv_to_rgb(hue + 8.0, 0.55 + 0.35 * sat, 0.28 + 0.22 * sat),
        c2: hsv_to_rgb(hue - 28.0, 0.35 + 0.45 * sat, 0.97),
        light: false,
    }
}

/// Índice del fondo negro puro (ignora la paleta; los textos siempre son claros).
pub const STYLE_BLACK: usize = 1;
/// Estilos totalmente estáticos (no necesitan repintado continuo).
pub const fn style_is_static(i: usize) -> bool {
    i <= 1
}

pub const STYLE_NAMES: &[&str] = &["Sólido", "Negro", "Degradado", "Aurora", "Ondas", "Estrellas", "Nebulosa", "Bokeh"];
