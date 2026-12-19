//! Campana sintetizada (sin ficheros de audio). El dispositivo solo se abre mientras suena,
//! así que en reposo la app no mantiene ningún stream de audio abierto.

use rodio::buffer::SamplesBuffer;
use rodio::DeviceSinkBuilder;
use std::num::NonZero;
use std::time::Duration;

const RATE: u32 = 44_100;

/// Un golpe de campana: parciales inarmónicos con decaimiento exponencial.
fn bell(volume: f32) -> Vec<f32> {
    const PARTIALS: [(f32, f32, f32); 5] =
        [(1.0, 1.0, 2.4), (2.0, 0.45, 3.2), (2.76, 0.30, 4.5), (5.4, 0.12, 6.5), (0.5, 0.35, 1.6)];
    let base = 659.25; // Mi5
    let secs = 2.6;
    let n = (RATE as f32 * secs) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let attack = (t / 0.004).min(1.0);
        let mut v = 0.0;
        for (ratio, amp, decay) in PARTIALS {
            v += amp * (std::f32::consts::TAU * base * ratio * t).sin() * (-t * decay).exp();
        }
        out.push(v * attack * 0.32 * volume);
    }
    out
}

pub fn play_chime(volume: f32) {
    std::thread::spawn(move || {
        let mut sink = match DeviceSinkBuilder::open_default_sink() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("tcron: no se pudo abrir el audio: {e}");
                return;
            }
        };
        sink.log_on_drop(false);
        let strike = bell(volume.clamp(0.0, 1.0));
        // Dos golpes: el segundo, algo más grave y suave.
        let gap = (RATE as f32 * 0.9) as usize;
        let mut mix = vec![0.0f32; strike.len() + gap];
        for (i, v) in strike.iter().enumerate() {
            mix[i] += v;
            mix[i + gap] += v * 0.7;
        }
        let total = mix.len() as f32 / RATE as f32;
        let buf = SamplesBuffer::new(NonZero::new(1).unwrap(), NonZero::new(RATE).unwrap(), mix);
        sink.mixer().add(buf);
        std::thread::sleep(Duration::from_secs_f32(total + 0.3));
    });
}
