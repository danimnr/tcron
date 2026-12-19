//! Lógica de tiempo: cronómetro y cuenta atrás. Sin dependencias de UI.

use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Stopwatch,
    Countdown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunState {
    Idle,
    Running,
    Paused,
    Finished,
}

/// Acumulador de tiempo con pausa.
#[derive(Default, Clone, Copy)]
struct Timer {
    acc: Duration,
    started: Option<Instant>,
}

impl Timer {
    fn elapsed(&self) -> Duration {
        self.acc + self.started.map_or(Duration::ZERO, |s| s.elapsed())
    }
    fn running(&self) -> bool {
        self.started.is_some()
    }
    fn start(&mut self) {
        if self.started.is_none() {
            self.started = Some(Instant::now());
        }
    }
    fn pause(&mut self) {
        if let Some(s) = self.started.take() {
            self.acc += s.elapsed();
        }
    }
    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Clone, Copy)]
pub struct Lap {
    pub split: Duration,
    pub total: Duration,
}

pub struct Stopwatch {
    timer: Timer,
    pub laps: Vec<Lap>,
}

impl Stopwatch {
    fn new() -> Self {
        Self { timer: Timer::default(), laps: Vec::new() }
    }

    pub fn elapsed(&self) -> Duration {
        self.timer.elapsed()
    }

    pub fn state(&self) -> RunState {
        if self.timer.running() {
            RunState::Running
        } else if self.timer.acc.is_zero() {
            RunState::Idle
        } else {
            RunState::Paused
        }
    }

    pub fn toggle(&mut self) {
        if self.timer.running() { self.timer.pause() } else { self.timer.start() }
    }

    pub fn reset(&mut self) {
        self.timer.reset();
        self.laps.clear();
    }

    pub fn lap(&mut self) {
        if !self.timer.running() {
            return;
        }
        let total = self.timer.elapsed();
        let prev = self.laps.last().map_or(Duration::ZERO, |l| l.total);
        self.laps.push(Lap { split: total.saturating_sub(prev), total });
    }
}

pub struct Countdown {
    timer: Timer,
    total: Duration,
    finished: bool,
}

pub const MAX_COUNTDOWN: Duration = Duration::from_secs(99 * 3600 + 59 * 60 + 59);

impl Countdown {
    fn new(total: Duration) -> Self {
        Self { timer: Timer::default(), total: total.min(MAX_COUNTDOWN), finished: false }
    }

    pub fn total(&self) -> Duration {
        self.total
    }

    pub fn remaining(&self) -> Duration {
        if self.finished { Duration::ZERO } else { self.total.saturating_sub(self.timer.elapsed()) }
    }

    pub fn state(&self) -> RunState {
        if self.finished {
            RunState::Finished
        } else if self.timer.running() {
            RunState::Running
        } else if self.timer.acc.is_zero() {
            RunState::Idle
        } else {
            RunState::Paused
        }
    }

    /// 0 = recién empezado, 1 = terminado.
    pub fn progress(&self) -> f32 {
        if self.total.is_zero() {
            return 0.0;
        }
        (1.0 - self.remaining().as_secs_f32() / self.total.as_secs_f32()).clamp(0.0, 1.0)
    }

    /// Cambia la duración. Solo permitido en reposo salvo `force` (p. ej. "+1 min").
    pub fn set_total(&mut self, d: Duration) {
        self.total = d.min(MAX_COUNTDOWN);
    }

    pub fn toggle(&mut self) {
        match self.state() {
            RunState::Finished => self.reset(),
            RunState::Running => self.timer.pause(),
            _ => {
                if !self.total.is_zero() {
                    self.timer.start();
                }
            }
        }
    }

    pub fn reset(&mut self) {
        self.timer.reset();
        self.finished = false;
    }

    /// Añade tiempo al total (si ya acabó, reinicia con ese tiempo).
    pub fn add(&mut self, d: Duration) {
        if self.finished {
            self.reset();
        }
        self.total = (self.total + d).min(MAX_COUNTDOWN);
    }

    /// Devuelve `true` exactamente una vez, cuando la cuenta atrás llega a cero.
    pub fn poll_finished(&mut self) -> bool {
        if self.timer.running() && self.timer.elapsed() >= self.total {
            self.timer.reset();
            self.finished = true;
            return true;
        }
        false
    }
}

pub struct Clock {
    pub mode: Mode,
    pub stopwatch: Stopwatch,
    pub countdown: Countdown,
}

impl Clock {
    pub fn new(mode: Mode, countdown_secs: u64) -> Self {
        let secs = if countdown_secs == 0 { 25 * 60 } else { countdown_secs };
        Self {
            mode,
            stopwatch: Stopwatch::new(),
            countdown: Countdown::new(Duration::from_secs(secs)),
        }
    }

    pub fn state(&self) -> RunState {
        match self.mode {
            Mode::Stopwatch => self.stopwatch.state(),
            Mode::Countdown => self.countdown.state(),
        }
    }

    /// Tiempo mostrado en pantalla para el modo activo.
    pub fn display(&self) -> Duration {
        match self.mode {
            Mode::Stopwatch => self.stopwatch.elapsed(),
            Mode::Countdown => self.countdown.remaining(),
        }
    }

    pub fn toggle(&mut self) {
        match self.mode {
            Mode::Stopwatch => self.stopwatch.toggle(),
            Mode::Countdown => self.countdown.toggle(),
        }
    }

    pub fn reset(&mut self) {
        match self.mode {
            Mode::Stopwatch => self.stopwatch.reset(),
            Mode::Countdown => self.countdown.reset(),
        }
    }

    /// Algún cronómetro está corriendo (aunque no sea el modo visible).
    pub fn any_running(&self) -> bool {
        self.stopwatch.state() == RunState::Running || self.countdown.state() == RunState::Running
    }
}

/// Descompone una duración en (horas, minutos, segundos, centésimas).
pub fn split_hmsc(d: Duration) -> (u32, u32, u32, u32) {
    let ms = d.as_millis() as u64;
    let h = (ms / 3_600_000) as u32;
    let m = ((ms / 60_000) % 60) as u32;
    let s = ((ms / 1000) % 60) as u32;
    let c = ((ms / 10) % 100) as u32;
    (h, m, s, c)
}

/// Formato compacto para vueltas y título: `m:ss.cc` o `h:mm:ss.cc`.
pub fn format_compact(d: Duration) -> String {
    let (h, m, s, c) = split_hmsc(d);
    if h > 0 { format!("{h}:{m:02}:{s:02}.{c:02}") } else { format!("{m:02}:{s:02}.{c:02}") }
}
