uniform vec2 u_res;
uniform vec2 u_origin;
uniform vec3 u_c0;
uniform vec3 u_c1;
uniform vec3 u_c2;
uniform vec3 u_styles;  // a, b, mix
uniform vec2 u_misc;    // time, light
uniform vec4 u_post;    // vignette, grain, brightness, pulse
out vec4 o_color;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

vec2 hash22(vec2 p) {
    float n = hash21(p);
    return vec2(n, hash21(p + n + 17.0));
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x),
               mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), f.x), f.y);
}

float fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 3; i++) {
        v += a * vnoise(p);
        p = p * 2.03 + vec2(17.3, 9.1);
        a *= 0.5;
    }
    return v / 0.875;
}

// p: coordenadas con y hacia arriba, altura = 1 (x en [-asp/2, asp/2]); uv: 0..1
vec3 sceneSolid(vec2 p, vec2 uv, float t) {
    float r = length(p * vec2(0.8, 1.0));
    return mix(u_c0, u_c1, smoothstep(1.15, 0.0, r) * 0.42);
}

vec3 sceneAurora(vec2 p, vec2 uv, float t) {
    vec3 col = mix(u_c0, u_c1, smoothstep(-0.6, 0.9, p.y) * 0.25);
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        vec2 c = vec2(sin(t * 0.11 * (1.0 + 0.27 * fi) + fi * 2.1) * 0.75,
                      cos(t * 0.09 * (1.0 + 0.21 * fi) + fi * 1.7) * 0.38);
        float d = length(p - c);
        float w = exp(-d * d * (2.0 + fi * 0.45));
        vec3 tint = (i % 2 == 0) ? u_c1 : mix(u_c1, u_c2, 0.75);
        col = mix(col, tint, w * (0.62 - 0.07 * fi));
    }
    // cortinas de luz
    float y = p.y + 0.13 * sin(p.x * 2.2 + t * 0.23) + 0.07 * sin(p.x * 5.1 - t * 0.37);
    float band = exp(-pow((y - 0.16) * 3.6, 2.0)) * (0.55 + 0.45 * sin(p.x * 1.3 + t * 0.15));
    col = mix(col, u_c2, band * 0.30);
    float band2 = exp(-pow((y + 0.22) * 4.4, 2.0)) * (0.5 + 0.5 * sin(p.x * 1.9 - t * 0.19 + 2.0));
    col = mix(col, mix(u_c1, u_c2, 0.5), band2 * 0.22);
    return col;
}

vec3 sceneWaves(vec2 p, vec2 uv, float t) {
    vec3 col = mix(u_c0, u_c1, smoothstep(-0.55, 0.95, p.y) * 0.55);
    for (int i = 0; i < 5; i++) {
        float fi = float(i);
        float y0 = -0.42 + 0.17 * fi;
        float w = y0 + 0.075 * sin(p.x * (1.5 + 0.35 * fi) + t * (0.14 + 0.04 * fi) + fi * 1.7)
                     + 0.04 * sin(p.x * 3.3 - t * (0.17 + 0.02 * fi) + fi * 0.9);
        float m = smoothstep(0.16, -0.16, p.y - w);
        col = mix(col, mix(u_c1, u_c2, fi / 4.0), m * 0.17);
    }
    return col;
}

vec3 sceneStars(vec2 p, vec2 uv, float t) {
    vec3 col = mix(u_c0, u_c1, smoothstep(-0.7, 1.0, -p.y) * 0.5 + 0.08);
    vec3 starCol = (u_misc.y > 0.5) ? u_c2 * 0.8 : mix(vec3(1.0), u_c2, 0.3);
    for (int l = 0; l < 3; l++) {
        float fl = float(l);
        float scale = 7.0 + 9.0 * fl;
        vec2 q = p * scale + vec2(t * (0.045 + 0.03 * fl), t * 0.012 * (fl + 1.0));
        vec2 id = floor(q);
        vec2 f = fract(q) - 0.5;
        vec2 r = hash22(id + fl * 31.0);
        float present = step(0.72 - 0.06 * fl, r.x);
        vec2 off = (hash22(id + 7.7) - 0.5) * 0.55;
        float d = length(f - off);
        float size = 0.025 + 0.05 * r.y * (1.0 - 0.25 * fl);
        float tw = 0.65 + 0.35 * sin(t * (0.5 + r.y * 1.4) + r.x * 40.0);
        float core = smoothstep(size, 0.0, d);
        float glow = exp(-d * d / (size * size * 7.0)) * 0.28;
        col += starCol * (core + glow) * tw * present * (0.9 - 0.18 * fl);
    }
    return col;
}

vec3 sceneNebula(vec2 p, vec2 uv, float t) {
    vec2 q = p * 1.35;
    float w = fbm(q * 1.4 - vec2(t * 0.020, -t * 0.015));
    float f = fbm(q + vec2(t * 0.030, t * 0.012) + w * 1.6);
    vec3 col = mix(u_c0, u_c1, smoothstep(0.22, 0.78, f));
    float g = fbm(q * 1.9 + f * 2.2 - t * 0.025);
    col = mix(col, u_c2, smoothstep(0.55, 0.98, g) * 0.5 * smoothstep(0.3, 0.7, f));
    return col;
}

vec3 sceneBokeh(vec2 p, vec2 uv, float t) {
    vec3 col = mix(u_c0, u_c1, smoothstep(-0.7, 0.9, p.y) * 0.45);
    float asp = u_res.x / u_res.y;
    for (int i = 0; i < 16; i++) {
        float fi = float(i);
        float h1 = hash21(vec2(fi, 1.3));
        float h2 = hash21(vec2(fi, 7.1));
        float h3 = hash21(vec2(fi, 3.7));
        float h4 = hash21(vec2(fi, 9.9));
        float x = (h1 - 0.5) * (asp + 0.4) + 0.06 * sin(t * (0.07 + 0.05 * h4) + fi);
        float y = fract(h2 + t * (0.010 + 0.014 * h3)) * 2.5 - 1.25;
        float r = 0.05 + 0.13 * h3;
        float d = length(p - vec2(x, y));
        float disk = smoothstep(r, r * 0.55, d);
        float ring = smoothstep(r * 0.16, 0.0, abs(d - r * 0.9));
        float fade = smoothstep(-1.25, -0.8, y) * smoothstep(1.25, 0.8, y);
        vec3 tint = mix(u_c1, u_c2, h4);
        col += tint * (disk * 0.07 + ring * 0.08) * fade * (0.5 + 0.7 * h1);
    }
    return col;
}

vec3 sceneGradient(vec2 p, vec2 uv, float t) {
    // Degradado lineal de tres colores; el ángulo deriva muy lentamente.
    float a = 0.95 + 0.12 * sin(t * 0.035);
    float g = dot(p, vec2(cos(a), sin(a)));
    vec3 col = mix(u_c0, u_c1, smoothstep(-0.75, 0.35, g));
    return mix(col, u_c2, smoothstep(0.05, 1.05, g) * 0.6);
}

vec3 scene(int s, vec2 p, vec2 uv, float t) {
    if (s == 1) return vec3(0.0);
    if (s == 2) return sceneGradient(p, uv, t);
    if (s == 3) return sceneAurora(p, uv, t);
    if (s == 4) return sceneWaves(p, uv, t);
    if (s == 5) return sceneStars(p, uv, t);
    if (s == 6) return sceneNebula(p, uv, t);
    if (s == 7) return sceneBokeh(p, uv, t);
    return sceneSolid(p, uv, t);
}

void main() {
    vec2 frag = gl_FragCoord.xy - u_origin;
    vec2 uv = frag / u_res;
    vec2 p = (frag - 0.5 * u_res) / u_res.y;
    float t = u_misc.x;

    int a = int(u_styles.x + 0.5);
    int b = int(u_styles.y + 0.5);
    float m = u_styles.z;
    vec3 col = scene(a, p, uv, t);
    if (m > 0.001 && b != a) {
        col = mix(col, scene(b, p, uv, t), m);
    }

    // Pulso suave al terminar la cuenta atrás.
    col += u_post.w * u_c2 * 0.22 * (1.0 - 0.7 * smoothstep(0.0, 1.0, length(p)));

    col *= u_post.z;

    // Viñeta: oscurece (temas oscuros) o apaga (temas claros) los bordes.
    float vr = length(p * vec2(0.85, 1.0));
    float vig = smoothstep(0.35, 1.15, vr) * u_post.x;
    col = mix(col, (u_misc.y > 0.5) ? col * 0.80 : col * 0.18, vig);

    // Textura de grano estático + dither para eliminar bandas en degradados oscuros.
    float n = hash21(gl_FragCoord.xy) - 0.5;
    col += n * (1.0 / 255.0) + n * u_post.y * 0.045;

    o_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
