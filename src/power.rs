//! Evita que la pantalla se apague mientras el cronómetro corre (solo Windows por ahora).

#[cfg(windows)]
pub fn keep_awake(on: bool) {
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, SetThreadExecutionState};
    // ES_CONTINUOUS se asocia al hilo que llama; la UI siempre llama desde el hilo principal.
    unsafe {
        SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS });
    }
}

#[cfg(not(windows))]
pub fn keep_awake(_on: bool) {}
