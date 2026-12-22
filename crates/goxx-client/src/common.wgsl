// Společný základ všech shaderů scény: kamera, světlo, stíny, obloha, mlha a vlny.

struct Light { pos: vec4f, color: vec4f };
struct Globals {
    vp: mat4x4f,
    inv_vp: mat4x4f,
    light_vp: array<mat4x4f, 2>,
    cam: vec4f,        // xyz poloha, w čas
    right: vec4f,
    up: vec4f,
    sun_dir: vec4f,    // xyz směr ke slunci, w síla
    sun_color: vec4f,  // w = noc 0..1
    ambient: vec4f,
    sky_top: vec4f,
    sky_hor: vec4f,    // w = oblačnost
    fog: vec4f,        // w = konec mlhy
    bg: vec4f,         // w = 1: jednobarevné pozadí místo oblohy
    params: vec4f,     // x = počet světel, y = stíny zapnuté
    sea: vec4f,        // x = hladina, y = výška vln, z = čas vln, w = 1: moře existuje
    sea_color: vec4f,  // w = průhlednost
    under: vec4f,      // barva vody, ve které je kamera; w = hustota (0 = kamera je na vzduchu)
    view: vec4f,       // xy rozměr obrazu, z blízká a w daleká rovina
    lights: array<Light, 32>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var shadow_map: texture_depth_2d_array;
@group(1) @binding(1) var shadow_smp: sampler_comparison;

fn shadow_at(w: vec3f, n: vec3f, view_dist: f32) -> f32 {
    if (g.params.y < 0.5) { return 1.0; }
    for (var c = 0; c < 2; c++) {
        let bias = select(0.28, 0.07, c == 0);
        let p = g.light_vp[c] * vec4f(w + n * bias, 1.0);
        let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
        if (all(uv > vec2f(0.01)) && all(uv < vec2f(0.99)) && p.z < 1.0) {
            var s = 0.0;
            let t = 1.0 / 2048.0;
            for (var x = -1; x <= 1; x++) {
                for (var y = -1; y <= 1; y++) {
                    s += textureSampleCompareLevel(shadow_map, shadow_smp, uv + vec2f(f32(x), f32(y)) * t, c, p.z - 0.0006);
                }
            }
            s /= 9.0;
            if (c == 1) { s = mix(s, 1.0, smoothstep(200.0, 260.0, view_dist)); }
            return s;
        }
    }
    return 1.0;
}

// ── Šum ──
fn hash3(p: vec3f) -> f32 {
    var q = fract(p * vec3f(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn noise(p: vec3f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash3(i), hash3(i + vec3f(1, 0, 0)), u.x), mix(hash3(i + vec3f(0, 1, 0)), hash3(i + vec3f(1, 1, 0)), u.x), u.y);
    let b = mix(mix(hash3(i + vec3f(0, 0, 1)), hash3(i + vec3f(1, 0, 1)), u.x), mix(hash3(i + vec3f(0, 1, 1)), hash3(i + vec3f(1, 1, 1)), u.x), u.y);
    return mix(a, b, u.z);
}
fn fbm(p: vec3f) -> f32 {
    return noise(p) * 0.5 + noise(p * 2.03) * 0.27 + noise(p * 4.1) * 0.15 + noise(p * 8.2) * 0.08;
}

// ── Obloha ──
// Záře nízkého slunce u obzoru; nejsilnější je na jeho straně.
fn dusk(c: vec3f, d: vec3f) -> vec3f {
    let glow = g.params.z;
    if (glow <= 0.0) { return c; }
    let side = dot(normalize(d.xz + vec2f(1e-4)), normalize(g.sun_dir.xz)) * 0.5 + 0.5;
    let low = exp(-max(d.y, 0.0) * 4.2);
    let tone = mix(vec3f(0.62, 0.40, 0.46), vec3f(1.25, 0.56, 0.20), side * side);
    return mix(c * (1.0 - 0.30 * glow), tone, glow * low * mix(0.30, 0.88, side * side * side));
}
fn sky(d: vec3f, sun_disc: bool) -> vec3f {
    let h = clamp(d.y, 0.0, 1.0);
    var c = dusk(mix(g.sky_hor.rgb, g.sky_top.rgb, pow(h, 0.55)), d);
    let night = g.sun_color.w;
    let s = max(dot(d, g.sun_dir.xyz), 0.0);
    c += g.sun_color.rgb * pow(s, 12.0) * 0.10 * (1.0 - night);
    if (sun_disc) {
        if (d.y > 0.015) {
            let p = d.xz / (d.y + 0.12);
            let n = fbm(vec3f(p * 1.6 + g.cam.w * 0.004, 3.7));
            let cover = 1.0 - g.sky_hor.w * 0.75;
            let a = smoothstep(cover - 0.18, cover + 0.16, n) * smoothstep(0.015, 0.16, d.y);
            let cc = mix(mix(vec3f(1.0), g.sky_hor.rgb, 0.25), vec3f(1.15, 0.62, 0.42), g.params.z * 0.75) * mix(1.0, 0.12, night) * (0.86 + 0.2 * n);
            c = mix(c, cc, a * 0.85);
        }
        if (night > 0.3) {
            let q = d * 190.0;
            let st = step(0.9975, hash3(floor(q))) * smoothstep(0.05, 0.3, d.y);
            c += vec3f(st) * night * 0.8;
            c += vec3f(0.85, 0.9, 1.0) * smoothstep(0.9988, 0.9992, s) * 1.6;
        } else {
            c += g.sun_color.rgb * smoothstep(0.9990, 0.9996, s) * 5.0;
        }
    }
    return c;
}

// ── Mlha a voda ──
// Pod hladinou mizí věci v barvě vody, nahoru je světleji.
fn deep(d: vec3f) -> vec3f { return g.under.rgb * mix(0.45, 1.5, smoothstep(-0.9, 0.9, d.y)); }
fn fogged(c: vec3f, w: vec3f) -> vec3f {
    if (g.bg.w > 0.5) { return c; }
    let d = w - g.cam.xyz;
    let dist = length(d);
    if (g.under.w > 0.0) {
        let k = exp(-dist * g.under.w * vec3f(1.5, 0.85, 0.75));
        return c * k + deep(d / max(dist, 1e-3)) * (1.0 - k);
    }
    let f = 1.0 - exp(-pow(dist / g.fog.w * 1.35, 2.2));
    return mix(c, dusk(g.fog.rgb, d / max(dist, 1e-3)), clamp(f, 0.0, 1.0));
}
// Stejné vlny počítá jádro (water.rs), proto lodě sedí na hladině.
fn wave1(p: vec2f, d: vec2f, k: f32, n: f32) -> vec3f {
    let a = dot(p, d) * k + g.sea.z * 6.2831853 * n / 300.0;
    return vec3f(sin(a), cos(a) * k * d);
}
// x = výška vlny, yz = sklon hladiny.
fn waves(p: vec2f) -> vec3f {
    return g.sea.y * (0.5 * wave1(p, vec2f(0.86, 0.51), 0.125, 55.0) + 0.3 * wave1(p, vec2f(-0.42, 0.91), 0.21, 83.0) + 0.2 * wave1(p, vec2f(0.17, -0.98), 0.37, 120.0));
}
// Světlo na dně: ubývá s hloubkou a tančí v něm odlesky vln. Nad hladinou je to 1.
fn sunk(w: vec3f) -> vec3f {
    if (g.sea.w < 0.5 || w.y > g.sea.x) { return vec3f(1.0); }
    let d = g.sea.x - w.y;
    let p = w.xz * 0.33 + w.y * 0.1;
    let t = g.sea.z * 0.7;
    let a = noise(vec3f(p + vec2f(t * 0.21, t * 0.13), t * 0.35));
    let b = noise(vec3f(p * 1.13 - vec2f(t * 0.17, t * 0.23), 7.0 - t * 0.3));
    let c = pow(clamp(1.0 - abs(a - b) * 2.4, 0.0, 1.0), 9.0) * smoothstep(0.0, 1.5, d) * exp(-d * 0.07);
    return exp(-d * vec3f(0.045, 0.02, 0.016)) * (1.0 + c * 1.6);
}

// ── Osvětlení terénu a trávy ──
fn lit(w: vec3f, n: vec3f, smooth_n: vec3f, albedo: vec3f, rough: f32, ao: f32) -> vec3f {
    let v = normalize(g.cam.xyz - w);
    let dist = distance(w, g.cam.xyz);
    let l = g.sun_dir.xyz;
    let nl = max(dot(n, l), 0.0);
    let sh = select(0.0, shadow_at(w, smooth_n, dist), nl > 0.0);
    let amb = g.ambient.rgb * mix(vec3f(0.60, 0.57, 0.54), vec3f(1.08, 1.12, 1.2), n.y * 0.5 + 0.5) * ao;
    let sun = g.sun_color.rgb * g.sun_dir.w;
    let wet = sunk(w);
    var c = albedo * (amb * min(wet, vec3f(1.0)) + sun * nl * sh * wet);
    let gloss = 1.0 - rough;
    c += sun * pow(max(dot(n, normalize(l + v)), 0.0), mix(8.0, 160.0, gloss * gloss)) * gloss * gloss * sh * 0.7;
    for (var k = 0u; k < u32(g.params.x); k++) {
        let d = g.lights[k].pos.xyz - w;
        let r = length(d);
        let a = clamp(1.0 - r / g.lights[k].pos.w, 0.0, 1.0);
        if (a > 0.0) { c += g.lights[k].color.rgb * a * a * max(dot(n, d / max(r, 0.01)) * 0.75 + 0.25, 0.0) * albedo; }
    }
    let fres = pow(1.0 - max(dot(n, v), 0.0), 4.0) * gloss * 0.35;
    return mix(c, sky(normalize(reflect(-v, n) * vec3f(1.0, 0.9, 1.0) + vec3f(0.0, 0.05, 0.0)), false), fres);
}
