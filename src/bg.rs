//! Fondo animado en GPU: un único triángulo a pantalla completa y un fragment shader.
//! Coste en reposo: cero (solo se repinta si el fondo está animado).

use eframe::egui_glow::ShaderVersion;
use eframe::glow::{self, HasContext};

#[derive(Clone, Copy, Debug)]
pub struct BgParams {
    pub c0: [f32; 3],
    pub c1: [f32; 3],
    pub c2: [f32; 3],
    /// Estilo origen y destino del fundido entre fondos, y progreso del fundido.
    pub style_a: f32,
    pub style_b: f32,
    pub mix: f32,
    pub time: f32,
    pub light: f32,
    pub vignette: f32,
    pub grain: f32,
    pub brightness: f32,
    pub pulse: f32,
}

pub struct GlBg {
    program: glow::Program,
    vao: glow::VertexArray,
    u_res: Option<glow::UniformLocation>,
    u_origin: Option<glow::UniformLocation>,
    u_c0: Option<glow::UniformLocation>,
    u_c1: Option<glow::UniformLocation>,
    u_c2: Option<glow::UniformLocation>,
    u_styles: Option<glow::UniformLocation>,
    u_misc: Option<glow::UniformLocation>,
    u_post: Option<glow::UniformLocation>,
}

const VERT: &str = r#"
void main() {
    // Triángulo gigante que cubre toda la pantalla, sin buffers.
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const FRAG: &str = include_str!("bg.frag");

impl GlBg {
    /// `None` si el contexto OpenGL no soporta GLSL >= 1.40 / ES 3.0 o el shader no compila;
    /// en ese caso la app usa un fondo sólido.
    pub fn new(gl: &glow::Context) -> Option<Self> {
        let header = match ShaderVersion::get(gl) {
            ShaderVersion::Gl140 => "#version 140\n",
            ShaderVersion::Es300 => "#version 300 es\nprecision highp float;\nprecision highp int;\n",
            _ => return None,
        };
        unsafe {
            let program = gl.create_program().ok()?;
            let mut shaders = Vec::new();
            for (kind, src) in [(glow::VERTEX_SHADER, VERT), (glow::FRAGMENT_SHADER, FRAG)] {
                let sh = gl.create_shader(kind).ok()?;
                gl.shader_source(sh, &format!("{header}{src}"));
                gl.compile_shader(sh);
                if !gl.get_shader_compile_status(sh) {
                    eprintln!("tcron: shader de fondo: {}", gl.get_shader_info_log(sh));
                    gl.delete_shader(sh);
                    for s in shaders {
                        gl.delete_shader(s);
                    }
                    gl.delete_program(program);
                    return None;
                }
                gl.attach_shader(program, sh);
                shaders.push(sh);
            }
            gl.link_program(program);
            let ok = gl.get_program_link_status(program);
            for s in shaders {
                gl.detach_shader(program, s);
                gl.delete_shader(s);
            }
            if !ok {
                eprintln!("tcron: enlace del shader de fondo: {}", gl.get_program_info_log(program));
                gl.delete_program(program);
                return None;
            }
            let vao = gl.create_vertex_array().ok()?;
            let loc = |n: &str| gl.get_uniform_location(program, n);
            Some(Self {
                u_res: loc("u_res"),
                u_origin: loc("u_origin"),
                u_c0: loc("u_c0"),
                u_c1: loc("u_c1"),
                u_c2: loc("u_c2"),
                u_styles: loc("u_styles"),
                u_misc: loc("u_misc"),
                u_post: loc("u_post"),
                program,
                vao,
            })
        }
    }

    /// Dibuja en el viewport actual (egui ya lo ha ajustado al rectángulo del callback).
    pub fn paint(&self, gl: &glow::Context, origin_px: [f32; 2], size_px: [f32; 2], p: &BgParams) {
        unsafe {
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.uniform_2_f32(self.u_res.as_ref(), size_px[0], size_px[1]);
            gl.uniform_2_f32(self.u_origin.as_ref(), origin_px[0], origin_px[1]);
            gl.uniform_3_f32(self.u_c0.as_ref(), p.c0[0], p.c0[1], p.c0[2]);
            gl.uniform_3_f32(self.u_c1.as_ref(), p.c1[0], p.c1[1], p.c1[2]);
            gl.uniform_3_f32(self.u_c2.as_ref(), p.c2[0], p.c2[1], p.c2[2]);
            gl.uniform_3_f32(self.u_styles.as_ref(), p.style_a, p.style_b, p.mix);
            gl.uniform_2_f32(self.u_misc.as_ref(), p.time, p.light);
            gl.uniform_4_f32(self.u_post.as_ref(), p.vignette, p.grain, p.brightness, p.pulse);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    }

    pub fn destroy(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_program(self.program);
            gl.delete_vertex_array(self.vao);
        }
    }
}
