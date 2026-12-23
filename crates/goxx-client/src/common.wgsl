// Společný základ všech shaderů scény: kamera, světlo, stíny, obloha, mlha a vlny.

struct Light { pos: vec4f, color: vec4f };
struct Globals {
    vp: mat4x4f,
    inv_vp: mat4x4f,
    light_vp: array<mat4x4f, 3>,  // dva stíny a pohled ve směru deště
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
    params: vec4f,     // x = počet světel, y = stíny zapnuté, z = červánky, w = 1: mapa deště platí
    sea: vec4f,        // x = hladina, y = výška vln, z = čas vln, w = 1: moře existuje
    sea_color: vec4f,  // w = průhlednost
    under: vec4f,      // barva vody, ve které je kamera; w = hustota (0 = kamera je na vzduchu)
    view: vec4f,       // xy rozměr obrazu, z blízká a w daleká rovina
    sun_at: vec4f,     // xyz skutečná poloha slunce, w = velikost
    moon_at: vec4f,    // xyz poloha měsíce, w = velikost
    sun_tint: vec4f,   // xyz barva kotouče, w = hvězdy
    weather: vec4f,    // x = zataženo, y = mokro, z = sníh na zemi, w = záblesk
    wind: vec4f,       // xy = vítr (x, z), zw = posun mraků
    pano: vec4f,       // x = jas obrázku oblohy (0 = žádný), y = písek ve vzduchu
    drops: array<vec4f, 3>, // déšť, sníh, písek: xyz rychlost, w = množství
    lights: array<Light, 32>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var shadow_map: texture_depth_2d_array;
@group(1) @binding(1) var shadow_smp: sampler_comparison;
@group(1) @binding(2) var pano_tex: texture_2d<f32>;
@group(1) @binding(3) var pano_smp: sampler;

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
    // Posun drží vstup dál od celých čísel, kde by zaokrouhlení udělalo v šumu ostrý šev.
    var q = fract(p * vec3f(0.1031, 0.1030, 0.0973) + 1e-4);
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
    let side = dot(normalize(d.xz + vec2f(1e-4)), normalize(g.sun_at.xz)) * 0.5 + 0.5;
    let low = exp(-max(d.y, 0.0) * 4.2);
    let tone = mix(vec3f(0.62, 0.40, 0.46), vec3f(1.25, 0.56, 0.20), side * side);
    return mix(c * (1.0 - 0.30 * glow), tone, glow * low * mix(0.30, 0.88, side * side * side));
}
fn disc(d: vec3f, at: vec3f, r: f32) -> f32 {
    if (r <= 0.0 || dot(d, at) <= 0.0) { return 0.0; }
    let e = min(r * 0.15, 0.006);
    return smoothstep(r + e, r - e, length(cross(d, at)));
}
fn sky(d: vec3f, sun_disc: bool) -> vec3f {
    let h = clamp(d.y, 0.0, 1.0);
    let night = g.sun_color.w;
    let cover = g.weather.x;
    let flash = g.weather.w * vec3f(0.55, 0.60, 0.85);
    let plain = mix(g.sky_hor.rgb, g.sky_top.rgb, pow(h, 0.55));
    var c = dusk(plain, d);
    if (g.pano.x > 0.0) {
        let uv = vec2f(atan2(d.x, -d.z) / 6.2831853 + 0.5, acos(clamp(d.y, -1.0, 1.0)) / 3.1415927);
        c = mix(textureSampleLevel(pano_tex, pano_smp, uv, 0.0).rgb * g.pano.x, plain, max(cover * 0.9, g.pano.y));
    }
    let s = max(dot(d, g.sun_at.xyz), 0.0);
    c += g.sun_color.rgb * pow(s, 12.0) * 0.10 * (1.0 - night) * (1.0 - cover);
    if (sun_disc) {
        let open = 1.0 - cover;
        let up = smoothstep(-0.02, 0.03, d.y);
        if (g.sun_tint.w > 0.0) {
            let q = d * 190.0;
            let cell = floor(q) + 0.5;
            let k = hash3(cell);
            let many = 0.007 * min(g.sun_tint.w, 1.0) + 0.008 * max(g.sun_tint.w - 1.0, 0.0);
            // Jen buňky, jejichž střed leží na kouli, jinak by hvězda byla uříznutá.
            if (k > 1.0 - many && abs(length(cell) - 190.0) < 0.28) {
                let own = fract(k * 7919.0);
                let r = 0.13 + 0.26 * own * own;
                let blink = 0.8 + 0.2 * sin(g.cam.w * (1.0 + 3.0 * own) + k * 9000.0);
                let tint = mix(vec3f(1.0, 0.82, 0.62), vec3f(0.72, 0.84, 1.0), fract(own * 57.0));
                c += tint * smoothstep(r * 1.25, r * 0.5, distance(q, normalize(cell) * 190.0)) * smoothstep(0.02, 0.25, d.y) * min(g.sun_tint.w, 1.0) * blink * (0.6 + own);
            }
        }
        let m = disc(d, g.moon_at.xyz, 0.043 * g.moon_at.w);
        if (m > 0.0) {
            // Skvrny drží na měsíci, ne na obloze.
            let q = (d - g.moon_at.xyz) / max(0.043 * g.moon_at.w, 1e-3);
            c = mix(c, vec3f(1.36, 1.44, 1.6) / (1.0 + 0.45 * max(g.moon_at.w - 1.0, 0.0)) * (0.60 + 0.5 * smoothstep(0.25, 0.7, noise(q * 2.3 + 5.0) * 0.7 + noise(q * 6.1) * 0.3)), m * up * open * mix(0.25, 1.0, night));
        }
        c += g.sun_tint.rgb * g.sun_color.rgb * disc(d, g.sun_at.xyz, 0.036 * g.sun_at.w) * 5.0 * up * open * open;
        if (d.y > 0.015) {
            let p = d.xz / (d.y + 0.12);
            let n = fbm(vec3f(p * 1.6 + g.wind.zw, 3.7 + g.cam.w * 0.002));
            let edge = 1.0 - mix(g.sky_hor.w, 1.0, cover) * 0.75 - cover * 0.45;
            let a = smoothstep(edge - 0.18, edge + 0.16, n) * smoothstep(0.015, 0.16, d.y);
            let white = mix(mix(vec3f(1.0), g.sky_hor.rgb, 0.25), vec3f(1.15, 0.62, 0.42), g.params.z * 0.75) * mix(1.0, 0.05, night);
            let grey = mix(g.sky_top.rgb, g.sky_hor.rgb, 0.55) * (0.62 + 0.95 * n);
            c = mix(c, mix(white * (0.86 + 0.2 * n), grey, cover) + flash * n, a * mix(0.85, 0.97, cover) * (1.0 - g.pano.y * 0.8));
        }
    }
    return c + flash * 0.35;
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

// ── Déšť a sníh na povrchu ──
// Je místo pod širým nebem? Mapa deště se dívá odkud prší.
fn open_sky(w: vec3f) -> f32 {
    if (g.params.w < 0.5) { return 1.0; }
    let p = g.light_vp[2] * vec4f(w, 1.0);
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    if (any(uv < vec2f(0.005)) || any(uv > vec2f(0.995)) || p.z > 1.0) { return 1.0; }
    let t = 1.5 / 2048.0;
    let z = p.z - 0.0003;
    return (textureSampleCompareLevel(shadow_map, shadow_smp, uv + vec2f(t, t * 0.4), 2, z)
        + textureSampleCompareLevel(shadow_map, shadow_smp, uv + vec2f(-t * 0.4, t), 2, z)
        + textureSampleCompareLevel(shadow_map, shadow_smp, uv + vec2f(-t, -t * 0.4), 2, z)
        + textureSampleCompareLevel(shadow_map, shadow_smp, uv + vec2f(t * 0.4, -t), 2, z)) * 0.25;
}
// Kroužky po kapkách, vrací náklon hladiny.
fn rings(p: vec2f) -> vec2f {
    var o = vec2f(0.0);
    for (var k = 0; k < 2; k++) {
        let q = p * (0.75 + 0.45 * f32(k)) + f32(k) * 17.3;
        let c = floor(q);
        let t = g.cam.w * 1.5 + hash3(vec3f(c, f32(k))) * 9.0;
        let n = floor(t) % 64.0;
        let at = vec2f(hash3(vec3f(c, n + 1.7)), hash3(vec3f(c.yx, n + 5.1))) * 0.5 + 0.25;
        let d = fract(q) - at;
        let r = length(d);
        let age = fract(t);
        let x = clamp((r - age * 0.30) * 42.0, -3.1416, 3.1416);
        o += d / max(r, 0.02) * sin(x) * (1.0 - age) * smoothstep(0.30, 0.24, r);
    }
    return o * min(g.drops[0].w * 2.0, 1.0);
}
struct Skin { albedo: vec3f, n: vec3f, rough: f32 };
// Mokro ztmaví a rozleští povrch, sníh ho zasype shora.
fn weathered(w: vec3f, n: vec3f, base: vec3f, albedo: vec3f, rough: f32) -> Skin {
    var o = Skin(albedo, n, rough);
    if (g.weather.y + g.weather.z < 0.01 || g.bg.w > 0.5 || (g.sea.w > 0.5 && w.y < g.sea.x)) { return o; }
    let open = open_sky(w + base * 0.12 + vec3f(0.0, 0.12, 0.0));
    let up = smoothstep(0.35, 0.95, base.y);
    let wet = g.weather.y * open * mix(0.45, 1.0, up);
    if (wet > 0.01) {
        let puddle = smoothstep(0.52, 0.66, noise(vec3f(w.xz * 0.11, 2.0)) * 0.8 + noise(vec3f(w.xz * 0.5, 9.0)) * 0.2) * smoothstep(0.985, 0.998, base.y) * smoothstep(0.55, 1.0, wet);
        o.albedo *= mix(1.0, mix(0.86, 0.55, rough), max(wet * 0.8, puddle));
        o.rough = mix(rough, mix(0.32, 0.05, puddle), wet);
        o.n = mix(n, base, puddle * 0.95);
        let near = smoothstep(60.0, 20.0, distance(w, g.cam.xyz));
        if (near > 0.0 && up > 0.5) {
            let r = rings(w.xz) * near * mix(0.10, 0.34, puddle) * open;
            o.n += vec3f(r.x, 0.0, r.y);
        }
        o.n = normalize(o.n);
    }
    if (g.weather.z > 0.01) {
        let k = noise(w * 0.75) * 0.6 + noise(w * 2.9) * 0.4;
        let s = smoothstep(0.0, 0.32, g.weather.z * 1.32 - k) * smoothstep(0.30, 0.72, base.y + (k - 0.5) * 0.35) * open;
        o.albedo = mix(o.albedo, vec3f(0.95, 0.93, 0.90), s);
        o.rough = mix(o.rough, 0.82, s);
        o.n = normalize(mix(o.n, base, s * 0.7));
    }
    return o;
}
