//! Preferencias persistentes (JSON en el directorio de configuración del sistema).

use crate::clock::Mode;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum DigitAnim {
    Slide,
    Fade,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum TextTone {
    Auto,
    Accent,
    Soft,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    pub mode: Mode,
    pub countdown_secs: u64,
    /// Índice en `PALETTES`, o `CUSTOM`.
    pub palette: usize,
    pub custom_hue: f32,
    pub custom_sat: f32,
    /// Índice en `STYLE_NAMES`.
    pub style: usize,
    pub anim_speed: f32,
    pub vignette: f32,
    pub brightness: f32,
    pub grain: f32,
    /// 0 = fina, 1 = ligera, 2 = normal, 3 = media.
    pub weight: usize,
    pub clock_scale: f32,
    pub digit_anim: DigitAnim,
    pub text_tone: TextTone,
    pub halo: f32,
    pub show_centis: bool,
    pub always_hours: bool,
    pub show_progress: bool,
    pub sound: bool,
    pub volume: f32,
    /// Límite de fotogramas con animaciones: 0 = 30 fps, 1 = 60 fps, 2 = frecuencia de la pantalla.
    pub fps_mode: usize,
    pub autohide_ui: bool,
    pub keep_awake: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Stopwatch,
            countdown_secs: 25 * 60,
            palette: 1,
            custom_hue: 265.0,
            custom_sat: 0.6,
            style: 3,
            anim_speed: 0.7,
            vignette: 0.45,
            brightness: 1.0,
            grain: 0.25,
            weight: 1,
            clock_scale: 1.0,
            digit_anim: DigitAnim::Slide,
            text_tone: TextTone::Auto,
            halo: 0.5,
            show_centis: true,
            always_hours: false,
            show_progress: true,
            sound: true,
            volume: 0.6,
            fps_mode: 1,
            autohide_ui: true,
            keep_awake: true,
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join("Tcron").join("settings.json"))
    }

    pub fn load() -> Self {
        let mut s: Settings = Self::path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        s.sanitize();
        s
    }

    /// Mantiene los valores dentro de rangos válidos aunque el JSON se edite a mano.
    fn sanitize(&mut self) {
        let fin = |v: f32, d: f32| if v.is_finite() { v } else { d };
        self.palette = self.palette.min(crate::theme::CUSTOM);
        self.style = self.style.min(crate::theme::STYLE_NAMES.len() - 1);
        self.weight = self.weight.min(3);
        self.custom_hue = fin(self.custom_hue, 265.0).rem_euclid(360.0);
        self.custom_sat = fin(self.custom_sat, 0.6).clamp(0.0, 1.0);
        self.anim_speed = fin(self.anim_speed, 0.7).clamp(0.0, 2.0);
        self.vignette = fin(self.vignette, 0.45).clamp(0.0, 1.0);
        self.brightness = fin(self.brightness, 1.0).clamp(0.4, 1.4);
        self.grain = fin(self.grain, 0.25).clamp(0.0, 1.0);
        self.clock_scale = fin(self.clock_scale, 1.0).clamp(0.5, 1.5);
        self.halo = fin(self.halo, 0.5).clamp(0.0, 1.0);
        self.volume = fin(self.volume, 0.6).clamp(0.0, 1.0);
        self.fps_mode = self.fps_mode.min(2);
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            // Escritura atómica: evita dejar un JSON a medias si se cierra durante el guardado.
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }
}
