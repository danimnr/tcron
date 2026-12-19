<div align="center">

<img src="assets/logo.png" alt="Tcron" width="128" height="128">

# Tcron

**Un cronómetro y una cuenta atrás hechos para concentrarte.**
Sin internet, sin cuentas, sin ruido. Ligero, fluido y bonito.

[![CI](https://github.com/danimnr/tcron/actions/workflows/ci.yml/badge.svg)](https://github.com/danimnr/tcron/actions/workflows/ci.yml)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-6366f1.svg)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-2024-f74c00?logo=rust&logoColor=white)
![Plataformas](https://img.shields.io/badge/Windows%2011%20·%20Linux-lightgrey)

</div>

<p align="center">
  <img src="docs/screenshots/hero.jpg" alt="Cronómetro con vueltas" width="49%">
  <img src="docs/screenshots/countdown.jpg" alt="Cuenta atrás" width="49%">
  <img src="docs/screenshots/stars.jpg" alt="Fondo de estrellas" width="49%">
  <img src="docs/screenshots/settings.jpg" alt="Panel de personalización" width="49%">
</p>

---

## ✨ Por qué Tcron

Tcron hace una sola cosa: medir tiempo mientras estudias o trabajas. Todo lo demás se aparta de tu camino.

- 🕯️ **Calma por diseño.** Las animaciones son lentas y suaves, nunca abruptas ni llamativas.
- 🪶 **Casi no consume.** Con un fondo estático usa 0 % de CPU: no dibuja nada hasta que cambia un segundo.
- 📴 **100 % offline.** Sin telemetría, sin red, sin cuenta. Tus ajustes son un JSON local.
- 🎨 **Muy personalizable.** Fondos, colores, tipografía del reloj, resplandor, animaciones y más.

## 🚀 Características

| | |
|---|---|
| ⏱️ **Cronómetro** | Centésimas, vueltas con la mejor resaltada, horas que aparecen solas. |
| ⏳ **Cuenta atrás** | Ajusta con flechas, rueda del ratón o atajos (5 · 10 · 15 · 25 · 45 min · 1 h · 90 min) y `+1'`. Campana suave al terminar. |
| 🖥️ **Pantalla completa** | `F` / `F11` / doble clic. La interfaz y el cursor se ocultan solos al concentrarte. |
| 🌌 **Fondos animados** | Sólido, Negro puro, Degradado, Aurora, Ondas, Estrellas, Nebulosa y Bokeh, calculados en GPU. |
| 🎨 **Colores** | 11 paletas (claras y oscuras) y un color personalizado por tono e intensidad. |
| 🔢 **El reloj, a tu gusto** | Grosor, tamaño, animación de los dígitos (deslizar / fundido / ninguna), color del texto, resplandor. |
| 🔋 **Fluidez ajustable** | 30 fps (ahorro), 60 fps o la frecuencia de tu pantalla. Sin foco baja sola a 30. |
| 💡 **Pantalla encendida** | Evita que se apague la pantalla mientras corre el tiempo (Windows). |

## 📥 Instalación

### Windows 11

Descarga desde [Releases](https://github.com/danimnr/tcron/releases):

- **`Tcron-X.Y.Z.msi`**: instalador por usuario (no pide permisos de administrador), crea el acceso directo en el menú Inicio.
- **`Tcron-vX.Y.Z-windows-x64.zip`**: versión portable, solo `tcron.exe`.

### Compilar desde el código

Necesitas [Rust](https://rustup.rs) (estable reciente).

```bash
git clone https://github.com/danimnr/tcron.git
cd tcron
cargo build --release
# Windows: target\release\tcron.exe   ·   Linux: target/release/tcron
```

Para generar el instalador `.msi` (Windows, requiere [WiX Toolset 3](https://github.com/wixtoolset/wix3/releases)):

```powershell
.\installer\build-msi.ps1      # → target\Tcron.msi
```

En **Windows** hace falta el toolchain MSVC (Visual Studio Build Tools) para compilar.
En **Debian / Ubuntu**:

```bash
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev \
                 libwayland-dev libx11-dev libgl1-mesa-dev
```

## ⌨️ Atajos

| Tecla | Acción |
|---|---|
| `Espacio` · `Enter` | Iniciar / pausar |
| `R` | Reiniciar |
| `L` | Marcar vuelta |
| `F` · `F11` · doble clic | Pantalla completa |
| `Esc` | Cerrar el panel / salir de pantalla completa |
| `M` | Cambiar entre cronómetro y cuenta atrás |
| `B` | Siguiente fondo |
| `T` | Siguiente color |
| `S` | Abrir / cerrar el panel de ajustes |

## ⚙️ Ajustes

Se guardan automáticamente en:

- Windows: `%APPDATA%\Tcron\settings.json`
- Linux: `~/.config/Tcron/settings.json`

Borra el archivo (o usa **Restablecer ajustes** en el panel) para volver a los valores por defecto.

## 🧱 Cómo está hecho

- **Rust** + [`eframe`/`egui`](https://github.com/emilk/egui) con backend OpenGL (`glow`).
- El fondo es **un único fragment shader** (un triángulo a pantalla completa): `src/bg.frag`.
- La ventana no usa marco del sistema: los botones de ventana (rojo, amarillo, verde) y el arrastre/redimensionado están hechos a mano. La interfaz está pintada a mano para controlar cada animación; los valores se suavizan con un filtro exponencial independiente de los fps.
- Repintado bajo demanda: solo se dibuja cuando algo cambia.
- Campana sintetizada con [`rodio`](https://github.com/RustAudio/rodio), sin archivos de audio; el dispositivo solo se abre mientras suena.

```
src/
├── main.rs       ventana y arranque
├── app.rs        estado, interfaz y animaciones
├── clock.rs      lógica de cronómetro y cuenta atrás
├── bg.rs/.frag   renderer de fondos en GPU
├── widgets.rs    botones, sliders, iconos
├── theme.rs      paletas y estilos de fondo
├── settings.rs   preferencias persistentes
└── audio.rs      campana sintetizada
```

## 🤝 Contribuir

Las ideas, los reportes y los PR son bienvenidos. Abre un [issue](https://github.com/danimnr/tcron/issues) para comentar cambios grandes antes de empezar.

Ideas pendientes: macOS, modo Pomodoro, fondos nuevos, localización.

## 📄 Licencia

[MIT](LICENSE) © danimnr.
La tipografía [Poppins](https://github.com/itfoundry/Poppins) se distribuye bajo la [SIL Open Font License 1.1](assets/fonts/OFL.txt).
