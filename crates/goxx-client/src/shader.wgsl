// Díly, obloha a částice (za common.wgsl).

struct VIn {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) quat: vec4f,
    @location(3) at: vec4f,     // xyz poloha, w neprůhlednost
    @location(4) size: vec4f,   // xyz velikost, w odrazivost
    @location(5) color: vec4f,  // xyz barva, w materiál
    @location(6) extra: vec4f,  // x zaoblení, y čepy/obličej, zw druhá barva (zabalená)
};
struct VOut {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) local: vec3f,
    @location(3) lnormal: vec3f,
    @location(4) @interpolate(flat) color: vec4f,
    @location(5) @interpolate(flat) size: vec4f,
    @location(6) @interpolate(flat) extra: vec4f,
    @location(7) @interpolate(flat) alpha: f32,
};

fn qrot(q: vec4f, v: vec3f) -> vec3f {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}
fn local_pos(i: VIn) -> vec3f {
    if (i.extra.x > 0.0) {
        let r = min(i.extra.x, min(i.size.x, min(i.size.y, i.size.z)) * 0.5);
        return sign(i.pos) * (i.size.xyz * 0.5 - r) + i.normal * r;
    }
    return i.pos * i.size.xyz;
}

@vertex fn vs_part(i: VIn) -> VOut {
    var o: VOut;
    let l = local_pos(i);
    let n = select(normalize(i.normal / max(i.size.xyz, vec3f(1e-3))), i.normal, i.extra.x > 0.0);
    o.world = i.at.xyz + qrot(i.quat, l);
    o.normal = qrot(i.quat, n);
    o.local = l;
    o.lnormal = n;
    o.clip = g.vp * vec4f(o.world, 1.0);
    o.color = i.color;
    o.size = i.size;
    o.extra = i.extra;
    o.alpha = i.at.w;
    return o;
}

// ── Stíny ──
@vertex fn vs_shadow0(i: VIn) -> @builtin(position) vec4f {
    return g.light_vp[0] * vec4f(i.at.xyz + qrot(i.quat, local_pos(i)), 1.0);
}
@vertex fn vs_shadow1(i: VIn) -> @builtin(position) vec4f {
    return g.light_vp[1] * vec4f(i.at.xyz + qrot(i.quat, local_pos(i)), 1.0);
}

struct SkyOut { @builtin(position) clip: vec4f, @location(0) ndc: vec2f };
@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    var o: SkyOut;
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    o.clip = vec4f(p, 1.0, 1.0);
    o.ndc = p;
    return o;
}
@fragment fn fs_sky(i: SkyOut) -> @location(0) vec4f {
    if (g.bg.w > 0.5) {
        return vec4f(g.bg.rgb * (1.08 - 0.16 * length(i.ndc)), 1.0);
    }
    let a = g.inv_vp * vec4f(i.ndc, 0.5, 1.0);
    let d = normalize(a.xyz / a.w - g.cam.xyz);
    if (g.under.w > 0.0) { return vec4f(deep(d), 1.0); }
    var c = sky(d, true);
    c = mix(c, dusk(g.fog.rgb, d), smoothstep(0.02, -0.12, d.y));
    return vec4f(c, 1.0);
}

// ── Materiály ──
struct Surf { albedo: vec3f, n: vec3f, rough: f32, metal: f32, emit: vec3f, alpha: f32 };

// Souřadnice na ploše, ke které míří normála (ve studech).
fn plane_uv(p: vec3f, n: vec3f) -> vec2f {
    let a = abs(n);
    if (a.y > a.x && a.y > a.z) { return p.xz; }
    if (a.x > a.z) { return p.zy; }
    return p.xy;
}
fn seg(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    let h = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return length(p - a - (b - a) * h);
}
fn ell(p: vec2f, r: vec2f) -> f32 { return (length(p / r) - 1.0) * min(r.x, r.y); }

fn face(kind: i32, p0: vec2f, skin: vec3f) -> vec3f {
    // p: x vpravo, y nahoru, zhruba -0.6..0.6
    var p = p0;
    let aa = 0.012;
    let ink = vec3f(0.07, 0.06, 0.08);
    let m = vec2f(abs(p.x), p.y);
    var c = skin;
    var d = 9.0;
    if (kind == 0) { // přátelský úsměv
        d = min(ell(m - vec2f(0.21, 0.12), vec2f(0.065, 0.11)), seg(m, vec2f(0.0, -0.215), vec2f(0.17, -0.165)) - 0.026);
        d = min(d, seg(m, vec2f(0.17, -0.165), vec2f(0.24, -0.10)) - 0.026);
    } else if (kind == 1) { // smích
        d = min(seg(m, vec2f(0.12, 0.08), vec2f(0.21, 0.17)) - 0.028, seg(m, vec2f(0.21, 0.17), vec2f(0.30, 0.08)) - 0.028);
        let mouth = max(ell(p - vec2f(0.0, -0.10), vec2f(0.25, 0.22)), p.y + 0.10);
        c = mix(c, vec3f(0.45, 0.08, 0.10), smoothstep(aa, -aa, mouth));
        c = mix(c, vec3f(0.95, 0.45, 0.45), smoothstep(aa, -aa, max(mouth, ell(p - vec2f(0.0, -0.32), vec2f(0.15, 0.10)))));
        c = mix(c, vec3f(1.0), smoothstep(aa, -aa, max(mouth, -p.y - 0.155)));
    } else if (kind == 2) { // frajer s obočím
        d = min(ell(m - vec2f(0.2, 0.1), vec2f(0.06, 0.085)), seg(p, vec2f(-0.05, -0.2), vec2f(0.22, -0.13)) - 0.026);
        d = min(d, seg(m, vec2f(0.09, 0.22), vec2f(0.30, 0.27)) - 0.026);
    } else if (kind == 3) { // překvapení
        let e = ell(m - vec2f(0.21, 0.12), vec2f(0.12, 0.14));
        c = mix(c, vec3f(1.0), smoothstep(aa, -aa, e));
        d = min(ell(m - vec2f(0.20, 0.12), vec2f(0.05, 0.06)), abs(e) - 0.012);
        d = min(d, ell(p - vec2f(0.0, -0.22), vec2f(0.07, 0.10)));
    } else if (kind == 4) { // mrknutí a jazyk
        d = min(ell(p - vec2f(-0.21, 0.12), vec2f(0.06, 0.10)), seg(p, vec2f(0.12, 0.11), vec2f(0.30, 0.13)) - 0.026);
        c = mix(c, vec3f(0.95, 0.42, 0.45), smoothstep(aa, -aa, ell(p - vec2f(0.09, -0.25), vec2f(0.07, 0.10))));
        d = min(d, seg(p, vec2f(-0.17, -0.18), vec2f(0.2, -0.18)) - 0.024);
    } else if (kind == 5) { // zombík
        let e = ell(m - vec2f(0.22, 0.10), vec2f(0.12, 0.10));
        c = mix(c, vec3f(0.92, 0.88, 0.55), smoothstep(aa, -aa, e));
        d = min(ell(p - vec2f(-0.2, 0.09), vec2f(0.03, 0.03)), ell(p - vec2f(0.25, 0.12), vec2f(0.03, 0.03)));
        d = min(d, abs(e) - 0.01);
        let mo = max(abs(p.x) - 0.23, abs(p.y + 0.22) - 0.085);
        c = mix(c, vec3f(0.2, 0.05, 0.06), smoothstep(aa, -aa, mo));
        let tooth = max(mo, 0.03 - abs(fract(p.x * 7.0) - 0.5) * 0.3 - (p.y + 0.22) * 0.4);
        c = mix(c, vec3f(0.85, 0.82, 0.65), smoothstep(aa, -aa, tooth) * step(-0.24, p.y));
    } else if (kind == 6) { // robot
        d = max(abs(m.x - 0.2) - 0.11, abs(m.y - 0.1) - 0.045);
        c = mix(c, vec3f(0.2, 0.95, 0.85), smoothstep(aa, -aa, d + 0.02));
        d = abs(d) - 0.014;
        let mm = max(abs(p.x) - 0.24, abs(p.y + 0.22) - 0.05);
        d = min(d, max(mm, 0.018 - abs(fract(p.x * 8.0) - 0.5) * 0.12));
    } else { // hvězdné oči
        let q = m - vec2f(0.21, 0.12);
        let a = atan2(q.x, q.y);
        let r = 0.085 + 0.045 * cos(5.0 * a);
        c = mix(c, vec3f(1.0, 0.76, 0.1), smoothstep(aa, -aa, length(q) - r));
        d = seg(m, vec2f(0.0, -0.22), vec2f(0.2, -0.14)) - 0.026;
    }
    return mix(c, ink, smoothstep(aa, -aa, d));
}

fn unpack(v: f32) -> vec3f {
    let u = u32(v);
    return pow(vec3f(f32(u & 255u), f32((u >> 8u) & 255u), f32((u >> 16u) & 255u)) / 255.0, vec3f(2.2));
}

fn shirt(kind: i32, p: vec3f, n: vec3f, base: vec3f, c2: vec3f) -> vec3f {
    let front = n.z < -0.5;
    if (kind == 1) { // G na hrudi
        let q = p.xy * vec2f(-1.0, 1.0) - vec2f(0.0, 0.12);
        let r = length(q);
        var d = abs(r - 0.42) - 0.11;
        let gap = max(-(q.x - 0.02), max(q.y - 0.33, -(q.y + 0.02)));
        d = max(d, -gap);
        d = min(d, max(abs(q.x - 0.28) - 0.24, abs(q.y + 0.06) - 0.10));
        if (front) { return mix(base, c2, smoothstep(0.015, -0.015, d)); }
    } else if (kind == 2) { // proužky
        return mix(base, c2, step(0.5, fract(p.y * 1.5)));
    } else if (kind == 3) { // potrhané
        let t = noise(vec3f(p.x * 6.0, p.y * 3.0, p.z * 6.0));
        return mix(base, c2, step(0.62, t));
    } else if (kind == 4) { // oblek
        if (front) {
            let a = abs(p.x);
            let v = 0.5 - (1.0 - p.y) * 0.42;
            var c = base;
            if (a < v) { c = vec3f(0.92); }
            if (a < 0.10 + (1.0 - p.y) * 0.03 && p.y > -0.35) { c = c2; }
            return c;
        }
    } else if (kind == 5) { // hvězda
        let q = p.xy;
        let r = 0.42 + 0.17 * cos(5.0 * atan2(q.x, q.y));
        if (front) { return mix(base, c2, smoothstep(0.015, -0.015, length(q) - r)); }
    } else if (kind == 6) { // mikina se zipem a kapsou
        if (front) {
            if (abs(p.x) < 0.035) { return c2; }
            let k = max(abs(p.x) - 0.62, abs(p.y + 0.5) - 0.27);
            if (abs(k) < 0.03) { return base * 0.55; }
        }
        if (p.y < -0.86) { return base * 0.7; }
    } else if (kind == 7) { // kostky
        return mix(base, c2, step(0.5, fract((floor(p.x * 2.0) + floor(p.y * 2.0) + floor(p.z * 2.0)) * 0.5)));
    }
    return base;
}

fn surface(i: VOut) -> Surf {
    var s: Surf;
    let mat_id = i32(i.color.w + 0.5);
    s.albedo = i.color.rgb;
    s.n = normalize(i.normal);
    s.rough = 0.55;
    s.metal = i.size.w;
    s.emit = vec3f(0.0);
    s.alpha = i.alpha;
    let p = i.local;
    let uv = plane_uv(p, i.lnormal);
    let far = smoothstep(260.0, 90.0, distance(i.world, g.cam.xyz));
    switch (mat_id) {
        case 0: { s.albedo *= 0.97 + 0.05 * noise(p * 9.0) * far; s.rough = 0.42; }
        case 1: { s.rough = 0.28; }
        case 2: {
            var q = p;
            if (i.size.x > i.size.y && i.size.x > i.size.z) { q = p.yxz; } else if (i.size.z > i.size.y) { q = p.xzy; }
            let w = noise(vec3f(q.x * 3.0, q.y * 0.35, q.z * 3.0) + 7.0);
            let g1 = abs(fract(w * 5.0) - 0.5) * 2.0;
            s.albedo *= mix(1.0, 0.80 + 0.26 * g1, far) * (0.95 + 0.1 * noise(vec3f(q.x * 14.0, q.y, q.z * 14.0)));
            s.rough = 0.7;
        }
        case 3: {
            let w = i.world;
            let n1 = noise(w * 0.35);
            let n2 = noise(w * vec3f(5.0, 2.0, 5.0));
            s.albedo *= mix(1.0, 0.72 + 0.32 * n1 + 0.22 * n2 * far, 0.9);
            s.albedo = mix(s.albedo, s.albedo * vec3f(1.12, 1.05, 0.7), noise(w * 0.08));
            s.rough = 0.95;
        }
        case 4: {
            let b = vec2f(uv.x / 2.4, uv.y / 1.1);
            let row = floor(b.y);
            let c = vec2f(b.x + 0.5 * (row - 2.0 * floor(row * 0.5)), b.y);
            let f = fract(c);
            let e = min(min(f.x, 1.0 - f.x) * 2.4, min(f.y, 1.0 - f.y) * 1.1);
            let m = smoothstep(0.05, 0.10, e);
            let v = hash3(vec3f(floor(c), 1.0));
            s.albedo = mix(s.albedo, mix(mix(s.albedo, vec3f(0.62), 0.55), s.albedo * (0.84 + 0.28 * v), m), far);
            s.rough = 0.85;
        }
        case 5: { s.albedo *= 0.90 + 0.12 * fbm(p * 1.3) + 0.06 * noise(p * 13.0) * far; s.rough = 0.9; }
        case 6: {
            s.albedo *= 0.94 + 0.10 * noise(vec3f(uv.x * 0.8, uv.y * 22.0, 0.0)) * far;
            s.rough = 0.25;
            s.metal = max(s.metal, 0.28);
        }
        case 7: { s.emit = i.color.rgb * 1.25 + 0.04; s.albedo = vec3f(0.0); }
        case 8: { s.albedo = mix(s.albedo, vec3f(0.85, 0.95, 1.0), 0.25 * fbm(p * 0.8)); s.rough = 0.12; s.metal = max(s.metal, 0.18); }
        case 9: { s.rough = 0.06; s.metal = max(s.metal, 0.12); }
        case 10: { s.albedo *= 0.88 + 0.2 * noise(i.world * 7.0) * far + 0.06 * noise(i.world); s.rough = 0.95; }
        case 11: {
            let l = noise(vec3f(p.x * 0.7, p.y * 2.6, p.z * 0.7) + 3.0);
            s.albedo *= 0.78 + 0.30 * l + 0.10 * noise(p * 6.0) * far;
            s.rough = 0.8;
        }
        case 12: {
            let w = i.world * 0.16;
            let t = g.cam.w * 0.10;
            let a = fbm(w + vec3f(t, 0.0, -t) + fbm(w * 1.7 - t) * 1.4);
            let k = smoothstep(0.42, 0.62, a);
            s.albedo = i.color.rgb * 0.16;
            s.emit = mix(i.color.rgb * vec3f(0.55, 0.32, 0.2), i.color.rgb * 1.5 + vec3f(0.55, 0.32, 0.0), k);
        }
        case 13: {
            let w = i.world.xz * 0.35;
            let t = g.cam.w;
            let h = vec2f(noise(vec3f(w * 1.4, t * 0.6)), noise(vec3f(w * 1.4 + 9.0, t * 0.6))) - 0.5;
            s.n = normalize(s.n + vec3f(h.x, 0.0, h.y) * 0.35 * far);
            s.albedo *= 0.85 + 0.3 * noise(vec3f(w * 0.8, t * 0.25));
            s.rough = 0.08;
            s.metal = max(s.metal, 0.22);
        }
        case 14: {
            let w = i.world;
            let a = fbm(w * 0.42);
            let crack = smoothstep(0.02, 0.10, abs(noise(w * vec3f(0.5, 0.9, 0.5) + a * 2.0) - 0.5));
            s.albedo *= (0.58 + 0.62 * a) * mix(1.0, 0.62 + 0.38 * crack, far);
            s.n = normalize(s.n + (vec3f(noise(w * 1.7), noise(w * 1.7 + 9.0), noise(w * 1.7 + 21.0)) - 0.5) * 0.55 * far);
            s.rough = 0.9;
        }
        case 15: { s.albedo *= 0.66 + 0.4 * fbm(i.world * 0.8) + 0.18 * noise(i.world * 5.0) * far; s.rough = 0.95; }
        case 16: { s.albedo *= 0.93 + 0.08 * fbm(i.world * 0.5); s.rough = 0.7; }
        case 17: {
            // Listí: okraj koruny je roztřepený a prosvítá jím obloha.
            let w = i.world;
            let leaf = noise(w * 1.9) * 0.55 + noise(w * 4.3) * 0.45;
            let v = normalize(g.cam.xyz - w);
            if (leaf < 0.66 - dot(s.n, v) * 0.85) { discard; }
            s.n = normalize(s.n + (vec3f(noise(w * 2.6), noise(w * 2.6 + 5.0), noise(w * 2.6 + 11.0)) - 0.5) * 1.5);
            s.albedo *= 0.45 + 0.95 * leaf;
            s.rough = 0.8;
        }
        case 20: {
            if (i.lnormal.z < -0.35) { s.albedo = face(i32(i.extra.y), vec2f(-p.x, p.y) / i.size.x * 1.05, s.albedo); }
            s.rough = 0.5;
        }
        case 21: { s.albedo = shirt(i32(i.extra.y), p, i.lnormal, s.albedo, unpack(i.extra.z)); s.rough = 0.75; }
        default: {}
    }
    // Čepy na horní ploše.
    if (mat_id < 20 && i.extra.y > 0.5 && i.lnormal.y > 0.9) {
        let q = fract(p.xz + 0.5 * (i.size.xz - 2.0 * floor(i.size.xz * 0.5))) - 0.5;
        let d = length(q);
        let ring = smoothstep(0.38, 0.33, d) * smoothstep(0.25, 0.30, d);
        s.n = normalize(s.n + vec3f(q.x, 0.0, q.y) * ring * 3.0 * far);
        s.albedo *= mix(1.0, 1.06, smoothstep(0.34, 0.30, d) * far);
    }
    // Lehce ztmavené hrany oddělují sousední kostky.
    if (mat_id < 20 && mat_id != 7 && mat_id != 12 && mat_id < 14 && i.extra.x == 0.0) {
        let h = i.size.xyz * 0.5 - abs(p);
        let a = abs(i.lnormal);
        let e = min(select(h.x, 9.0, a.x > 0.7), min(select(h.y, 9.0, a.y > 0.7), select(h.z, 9.0, a.z > 0.7)));
        s.albedo *= mix(1.0, 0.88 + 0.12 * smoothstep(0.0, 0.10, e), far);
    }
    return s;
}

@fragment fn fs_part(i: VOut) -> @location(0) vec4f {
    let s = surface(i);
    let v = normalize(g.cam.xyz - i.world);
    let dist = distance(i.world, g.cam.xyz);
    let n = s.n;
    let l = g.sun_dir.xyz;
    let nl = max(dot(n, l), 0.0);
    let sh = select(0.0, shadow_at(i.world, normalize(i.normal), dist), nl > 0.0);
    let sky_amt = n.y * 0.5 + 0.5;
    let amb = g.ambient.rgb * mix(vec3f(0.60, 0.57, 0.54), vec3f(1.08, 1.12, 1.2), sky_amt);
    let wet = select(vec3f(1.0), sunk(i.world), g.bg.w < 0.5);
    var c = s.albedo * (amb * min(wet, vec3f(1.0)) + g.sun_color.rgb * g.sun_dir.w * nl * sh * wet);
    let gloss = 1.0 - s.rough;
    let hv = normalize(l + v);
    let spec = pow(max(dot(n, hv), 0.0), mix(8.0, 160.0, gloss * gloss)) * gloss * gloss;
    c += g.sun_color.rgb * g.sun_dir.w * spec * sh * 0.9;
    for (var k = 0u; k < u32(g.params.x); k++) {
        let d = g.lights[k].pos.xyz - i.world;
        let r = length(d);
        let a = clamp(1.0 - r / g.lights[k].pos.w, 0.0, 1.0);
        if (a > 0.0) {
            let ld = d / max(r, 0.01);
            let w = max(dot(n, ld) * 0.75 + 0.25, 0.0);
            c += g.lights[k].color.rgb * a * a * w * (s.albedo + pow(max(dot(n, normalize(ld + v)), 0.0), 40.0) * gloss * 0.4);
        }
    }
    let fres = pow(1.0 - max(dot(n, v), 0.0), 4.0);
    let rf = clamp(s.metal + fres * gloss * 0.55, 0.0, 0.9);
    let rd = reflect(-v, n);
    c = mix(c, sky(normalize(vec3f(rd.x, abs(rd.y) * 0.9 + 0.05, rd.z)), false) * mix(vec3f(1.0), s.albedo * 1.4 + 0.2, 0.55), rf);
    c += s.emit;
    var alpha = s.alpha;
    if (i32(i.color.w + 0.5) == 9 || i32(i.color.w + 0.5) == 13) { alpha = clamp(alpha + fres * 0.45 + spec * sh, 0.0, 1.0); }
    return vec4f(fogged(c, i.world), alpha);
}

// ── Částice ──
struct PIn { @location(0) at: vec4f, @location(1) color: vec4f };
struct POut { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) color: vec4f, @location(2) @interpolate(flat) add: f32 };
@vertex fn vs_particle(@builtin(vertex_index) i: u32, p: PIn) -> POut {
    var q = array<vec2f, 6>(vec2f(-1, -1), vec2f(1, -1), vec2f(1, 1), vec2f(-1, -1), vec2f(1, 1), vec2f(-1, 1));
    var o: POut;
    let c = q[i];
    let r = abs(p.at.w);
    o.clip = g.vp * vec4f(p.at.xyz + (g.right.xyz * c.x + g.up.xyz * c.y) * r, 1.0);
    o.uv = c;
    o.color = p.color;
    o.add = select(0.0, 1.0, p.at.w < 0.0);
    return o;
}
@fragment fn fs_particle(i: POut) -> @location(0) vec4f {
    let d = length(i.uv);
    let a = smoothstep(1.0, 0.15, d) * i.color.a;
    // Předem násobená alfa: add = 1 jen přisvětluje, 0 kryje.
    return vec4f(i.color.rgb * a, a * (1.0 - i.add));
}
