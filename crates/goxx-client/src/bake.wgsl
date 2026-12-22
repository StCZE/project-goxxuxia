// Textury terénu počítané při startu: žádné obrázky z disku, vše z opakovatelného šumu.

struct V { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) layer: u32 };
@vertex fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) l: u32) -> V {
    var o: V;
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    o.clip = vec4f(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2f(p.x, 1.0 - p.y);
    o.layer = l;
    return o;
}

fn h2(p: vec2f) -> vec2f {
    var q = fract(vec3f(p.xyx) * vec3f(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}
fn wrap(p: vec2f, per: vec2f) -> vec2f { return p - per * floor(p / per); }
fn vn(p: vec2f, per: vec2f) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let h = array<f32, 4>(h2(wrap(i, per)).x, h2(wrap(i + vec2f(1, 0), per)).x, h2(wrap(i + vec2f(0, 1), per)).x, h2(wrap(i + vec2f(1, 1), per)).x);
    return mix(mix(h[0], h[1], u.x), mix(h[2], h[3], u.x), u.y);
}
fn n1(uv: vec2f, per: f32) -> f32 { return vn(uv * per, vec2f(per)); }
fn fb(uv: vec2f, per: f32, o: i32) -> f32 {
    var s = 0.0; var a = 0.5; var t = 0.0; var k = per;
    for (var i = 0; i < o; i++) { s += vn(uv * k + f32(i) * 3.0 * k, vec2f(k)) * a; t += a; a *= 0.5; k *= 2.0; }
    return s / t;
}
fn ridge(uv: vec2f, per: f32, o: i32) -> f32 {
    var s = 0.0; var a = 0.5; var t = 0.0; var k = per;
    for (var i = 0; i < o; i++) { s += (1.0 - abs(vn(uv * k, vec2f(k)) * 2.0 - 1.0)) * a; t += a; a *= 0.5; k *= 2.0; }
    return s / t;
}
// x = vzdálenost k nejbližšímu bodu, y = k hranici buňky, z = náhoda buňky.
fn cell(uv: vec2f, per: f32) -> vec3f {
    let p = uv * per;
    let i = floor(p);
    var a = 9.0; var b = 9.0; var id = 0.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            let c = i + vec2f(f32(x), f32(y));
            let r = h2(wrap(c, vec2f(per)) + 17.0);
            let d = distance(p, c + r);
            if (d < a) { b = a; a = d; id = r.x; } else if (d < b) { b = d; }
        }
    }
    return vec3f(a, b - a, id);
}

fn height(l: u32, uv: vec2f) -> f32 {
    switch (l) {
        case 0u: {
            let a = vn(uv * vec2f(150.0, 26.0) + vec2f(fb(uv, 8.0, 2) * 6.0, 0.0), vec2f(150.0, 26.0));
            let b = vn(uv * vec2f(28.0, 140.0) + vec2f(0.0, fb(uv, 9.0, 2) * 6.0), vec2f(28.0, 140.0));
            return max(a, b) * 0.7 + fb(uv, 7.0, 4) * 0.3;
        }
        case 1u: {
            // Kámen: vrstvy a zlomy různých velikostí, jen pár skutečných prasklin.
            let bent = uv + (vec2f(fb(uv, 5.0, 3), fb(uv + 0.5, 5.0, 3)) - 0.5) * 0.22;
            let a = cell(bent, 4.0);
            let b = cell(bent + 0.13, 11.0);
            let slab = a.z * 0.30 + b.z * 0.16 + a.x * 0.12;
            let crack = smoothstep(0.0, 0.05, a.y) * 0.10 + smoothstep(0.0, 0.09, b.y) * 0.05;
            let layer = abs(fract(uv.y * 6.0 + fb(uv, 4.0, 3) * 2.0) - 0.5) * 0.14;
            return clamp(slab + crack + layer + fb(uv, 9.0, 5) * 0.42 - 0.06, 0.0, 1.0);
        }
        case 2u: {
            let c = cell(uv, 34.0);
            return fb(uv, 7.0, 5) * 0.75 + smoothstep(0.40, 0.16, c.x) * step(0.80, c.z) * 0.25;
        }
        case 3u: {
            let r = sin((uv.y * 20.0 + fb(uv, 4.0, 3) * 3.0) * 6.2831853) * 0.5 + 0.5;
            return r * 0.35 + fb(uv, 6.0, 3) * 0.4 + n1(uv, 256.0) * 0.25;
        }
        case 4u: { return fb(uv, 4.0, 5) * 0.8 + n1(uv, 200.0) * 0.2; }
        case 5u: { return smoothstep(0.0, 0.05, cell(uv + fb(uv, 5.0, 3) * 0.12, 4.0).y) * 0.6 + fb(uv, 6.0, 4) * 0.4; }
        case 6u: { return fb(uv, 8.0, 4) * 0.5 + n1(uv, 180.0) * 0.3 + 0.1 - smoothstep(0.16, 0.05, cell(uv, 40.0).x) * 0.25; }
        case 7u: { return smoothstep(0.02, 0.30, cell(uv + (fb(uv, 5.0, 3) - 0.5) * 0.16, 5.0).y) * 0.75 + fb(uv, 12.0, 4) * 0.25; }
        default: { return fb(uv, 5.0, 4) * 0.7 + ridge(uv + 0.31, 7.0, 3) * 0.3; }
    }
}
fn color(l: u32, uv: vec2f, h: f32) -> vec3f {
    let big = fb(uv + 0.37, 3.0, 3);
    switch (l) {
        case 0u: { return mix(vec3f(0.030, 0.075, 0.012), mix(vec3f(0.150, 0.290, 0.040), vec3f(0.225, 0.300, 0.060), smoothstep(0.45, 0.75, big)), h * h * 1.45); }
        case 1u: { return mix(vec3f(0.050, 0.053, 0.062), vec3f(0.300, 0.300, 0.310), h * 1.1) * mix(vec3f(0.92, 0.96, 1.05), vec3f(1.08, 1.0, 0.90), big); }
        case 2u: {
            let c = cell(uv, 34.0);
            let peb = smoothstep(0.40, 0.22, c.x) * step(0.80, c.z);
            return mix(mix(vec3f(0.050, 0.030, 0.016), vec3f(0.235, 0.150, 0.080), h * 1.15), vec3f(0.20, 0.165, 0.125) * (0.2 + 0.9 * c.z), peb * 0.6);
        }
        case 3u: { return mix(vec3f(0.42, 0.315, 0.180), vec3f(0.70, 0.575, 0.375), h) * (0.92 + 0.16 * big); }
        case 4u: { return mix(vec3f(0.60, 0.69, 0.82), vec3f(0.90, 0.92, 0.95), h * 1.2); }
        case 5u: { return mix(vec3f(0.18, 0.36, 0.50), vec3f(0.52, 0.70, 0.80), h); }
        case 6u: { return vec3f(0.215, 0.212, 0.205) * (0.72 + 0.6 * h); }
        case 7u: { return mix(vec3f(0.012, 0.009, 0.008), vec3f(0.060, 0.045, 0.040), h); }
        default: { return vec3f(h); }
    }
}

struct Out { @location(0) color: vec4f, @location(1) detail: vec4f };
@fragment fn fs_bake(i: V) -> Out {
    var bump = array<f32, 9>(1.1, 3.4, 2.0, 1.1, 0.9, 0.7, 0.7, 2.6, 2.4);
    var rough = array<f32, 9>(0.92, 0.80, 0.95, 0.90, 0.62, 0.12, 0.85, 0.90, 0.0);
    let e = 1.0 / 512.0;
    // Střed a čtyři sousedé ve smyčce: rozepsané pod sebou je překladač DirectX zpracovával přes deset sekund.
    var h = 0.0;
    var slope = vec2f(0.0);
    for (var k = 0; k < 5; k++) {
        var side = vec2f(0.0);
        if (k == 1) { side.x = 1.0; } else if (k == 2) { side.x = -1.0; } else if (k == 3) { side.y = 1.0; } else if (k == 4) { side.y = -1.0; }
        let v = height(i.layer, i.uv + side * e);
        if (k == 0) { h = v; }
        slope += side * v;
    }
    let n = normalize(vec3f(-slope * bump[i.layer] * 7.0, 1.0));
    var o: Out;
    o.color = vec4f(clamp(color(i.layer, i.uv, h), vec3f(0.0), vec3f(1.0)), clamp(h, 0.0, 1.0));
    o.detail = vec4f(n.xy * 0.5 + 0.5, rough[i.layer], mix(0.55, 1.0, smoothstep(0.05, 0.6, h)));
    return o;
}

// Zmenšení na poloviční velikost pro vzdálené plochy.
@group(0) @binding(0) var a: texture_2d_array<f32>;
@group(0) @binding(1) var b: texture_2d_array<f32>;
@group(0) @binding(2) var smp: sampler;
@fragment fn fs_mip(i: V) -> Out {
    return Out(textureSampleLevel(a, smp, i.uv, i.layer, 0.0), textureSampleLevel(b, smp, i.uv, i.layer, 0.0));
}
