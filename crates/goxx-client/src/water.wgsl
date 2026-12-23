// Hladina: lom, pohlcování světla podle hloubky, odraz okolí a pěna u břehu (za common.wgsl).

// OpenGL neumí hloubku zároveň číst a testovat, tam si ji hladina porovná sama (hodnotu mění land.rs).
const BY_HAND = false;

@group(2) @binding(0) var depth: texture_multisampled_2d<f32>; // hloubka jako číslo, OpenGL ji jinak číst neumí
@group(2) @binding(1) var behind: texture_2d<f32>;
@group(2) @binding(2) var edge: sampler;
@group(2) @binding(3) var ripples: texture_2d_array<f32>;
@group(2) @binding(4) var tiled: sampler;

struct WOut {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) local: vec2f,
    @location(2) @interpolate(flat) color: vec4f,
    @location(3) @interpolate(flat) kind: vec2f,  // x = 1: moře s vlnami, y = 1: kulatý bazén
};

// Moře: síť vystředěná na kameru, u ní hustá a k obzoru řídká.
const CELLS: u32 = 160u;
fn reach(u: f32) -> f32 { return 130.0 * u + 2860.0 * u * u * u * u * u; }
@vertex fn vs_sea(@builtin(vertex_index) v: u32) -> WOut {
    var q = array<vec2u, 6>(vec2u(0, 0), vec2u(0, 1), vec2u(1, 1), vec2u(0, 0), vec2u(1, 1), vec2u(1, 0));
    let c = v / 6u;
    let uv = vec2f(vec2u(c % CELLS, c / CELLS) + q[v % 6u]) / f32(CELLS) * 2.0 - 1.0;
    let p = g.cam.xz + vec2f(reach(uv.x), reach(uv.y));
    let fade = 1.0 - smoothstep(90.0, 260.0, distance(p, g.cam.xz));
    var o: WOut;
    o.world = vec3f(p.x, g.sea.x + waves(p).x * fade, p.y);
    o.clip = g.vp * vec4f(o.world, 1.0);
    o.local = vec2f(0.0);
    o.color = g.sea_color;
    o.kind = vec2f(1.0, 0.0);
    return o;
}
struct PIn {
    @builtin(vertex_index) v: u32,
    @location(0) at: vec4f,     // xyz střed hladiny, w = kulatý
    @location(1) side: vec4f,   // xz směr strany X, zw = půlrozměry
    @location(2) color: vec4f,
};
@vertex fn vs_pool(i: PIn) -> WOut {
    var q = array<vec2f, 6>(vec2f(-1, -1), vec2f(-1, 1), vec2f(1, 1), vec2f(-1, -1), vec2f(1, 1), vec2f(1, -1));
    let c = q[i.v];
    let s = vec3f(i.side.x, 0.0, i.side.y);
    var o: WOut;
    o.world = i.at.xyz + s * c.x * i.side.z + vec3f(-s.z, 0.0, s.x) * c.y * i.side.w;
    o.clip = g.vp * vec4f(o.world, 1.0);
    o.local = c;
    o.color = i.color;
    o.kind = vec2f(0.0, i.at.w);
    return o;
}

fn linear(d: f32) -> f32 { return g.view.z * g.view.w / (g.view.w - d * (g.view.w - g.view.z)); }
fn depth_at(uv: vec2f) -> f32 { return textureLoad(depth, vec2i(clamp(uv, vec2f(0.0), vec2f(0.9999)) * g.view.xy), 0).r; }
fn place(uv: vec2f, d: f32) -> vec3f {
    let a = g.inv_vp * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    return a.xyz / a.w;
}
fn screen(w: vec3f) -> vec3f {
    let c = g.vp * vec4f(w, 1.0);
    return vec3f(c.xy / max(c.w, 1e-3) * vec2f(0.5, -0.5) + 0.5, c.w);
}
// Odraz toho, co je na obrazovce; w = jak moc mu věřit.
fn mirror(w: vec3f, r: vec3f, jitter: f32) -> vec4f {
    var t = 0.7 + jitter * 0.5;
    var last = 0.0;
    for (var i = 0; i < 30; i++) {
        let s = screen(w + r * t);
        if (s.z < 0.2 || any(s.xy < vec2f(0.0)) || any(s.xy > vec2f(1.0))) { break; }
        let z = linear(depth_at(s.xy));
        if (s.z > z + 0.02 && s.z - z < 1.5 + t * 0.30 && z < g.view.w * 0.9) {
            var a = last; var b = t;
            for (var k = 0; k < 5; k++) {
                let m = (a + b) * 0.5;
                let q = screen(w + r * m);
                if (q.z > linear(depth_at(q.xy))) { b = m; } else { a = m; }
            }
            let q = screen(w + r * b).xy;
            let e = min(min(q.x, 1.0 - q.x), min(q.y, 1.0 - q.y));
            return vec4f(textureSampleLevel(behind, edge, q, 0.0).rgb, smoothstep(0.0, 0.08, e));
        }
        last = t;
        t = t * 1.24 + 0.15;
    }
    return vec4f(0.0);
}
fn ripple(p: vec2f, dx: vec2f, dy: vec2f, k: f32, move_by: vec2f) -> vec2f {
    return textureSampleGrad(ripples, tiled, p * k + move_by * g.sea.z, 8, dx * k, dy * k).xy * 2.0 - 1.0;
}

@fragment fn fs_water(i: WOut) -> @location(0) vec4f {
    if (i.kind.y > 0.5 && length(i.local) > 1.0) { discard; }
    if (BY_HAND && i.clip.z > depth_at(i.clip.xy / g.view.xy)) { discard; }
    let w = i.world;
    let uv = i.clip.xy / g.view.xy;
    let to = g.cam.xyz - w;
    let dist = length(to);
    let v = to / dist;
    let dx = dpdx(w.xz);
    let dy = dpdy(w.xz);
    // Drobné vlnky ve třech velikostech přes skutečný sklon velkých vln.
    var bend = ripple(w.xz, dx, dy, 1.0 / 46.0, vec2f(0.011, 0.007)) * 0.55
        + ripple(w.zx, dy.yx, dx.yx, 1.0 / 19.0, vec2f(-0.017, 0.021)) * 0.38
        + ripple(w.xz, dx, dy, 1.0 / 7.3, vec2f(0.041, -0.033)) * 0.20
        + ripple(w.zx, dy.yx, dx.yx, 1.0 / 2.6, vec2f(0.09, 0.07)) * 0.22 * smoothstep(90.0, 10.0, dist);
    bend *= select(0.45, clamp(0.35 + g.sea.y * 0.65, 0.35, 1.4), i.kind.x > 0.5);
    if (g.drops[0].w > 0.0 && dist < 60.0) { bend += rings(w.xz) * 0.5 * smoothstep(60.0, 15.0, dist) * open_sky(w + vec3f(0.0, 0.3, 0.0)); }
    let slope = select(vec2f(0.0), waves(w.xz).yz * (1.0 - smoothstep(120.0, 420.0, dist)), i.kind.x > 0.5);
    var n = normalize(vec3f(-slope.x + bend.x * 0.55, 1.0, -slope.y + bend.y * 0.55));

    let sun = g.sun_color.rgb * g.sun_dir.w;
    let bright = g.ambient.rgb * 0.55 + sun * 0.42 * max(g.sun_dir.y, 0.15);

    // Hřeben vlny může být výš než kamera, i když je kamera nad hladinou.
    if (v.y < 0.0 && g.under.w > 0.0) {
        // Pohled zespodu: kolmo je vidět obloha, šikmo jen odraz hlubiny.
        let r = refract(-v, -n, 1.33);
        let open = select(0.0, smoothstep(0.0, 0.35, r.y), dot(r, r) > 0.0);
        let s = textureSampleLevel(behind, edge, clamp(uv + bend * 0.05, vec2f(0.001), vec2f(0.999)), 0.0).rgb;
        let above = mix(sky(normalize(vec3f(r.x, max(r.y, 0.02), r.z)), true), s, select(0.0, 1.0, linear(depth_at(uv)) < g.view.w * 0.9));
        return vec4f(fogged(mix(deep(-v) * 1.15, above * vec3f(0.75, 0.95, 1.0), open), w), 1.0);
    }

    // Dno pod hladinou, posunuté lomem. Co je před vodou, se lámat nesmí.
    let here = place(uv, depth_at(uv));
    let up = abs(normalize(cross(dpdx(here), dpdy(here)) + vec3f(0.0, 1e-7, 0.0)).y);
    let deepness = max(w.y - here.y, 0.0);
    var at = clamp(uv + bend * 0.055 * min(deepness * 0.35, 1.0) / (1.0 + dist * 0.02), vec2f(0.001), vec2f(0.999));
    var bed = place(at, depth_at(at));
    if (bed.y > w.y + 0.05) { at = uv; bed = here; }
    let path = min(distance(bed, w), 400.0);
    let clear = i.color.w;
    let k = exp(-path * mix(0.30, 0.018, sqrt(clear)) * vec3f(1.75, 0.80, 0.62));
    let body = i.color.rgb * bright * 1.9 + vec3f(0.02, 0.10, 0.09) * bright * smoothstep(9.0, 1.0, deepness) * 0.5;
    var c = textureSampleLevel(behind, edge, at, 0.0).rgb * k + body * (1.0 - k);

    // Odraz oblohy a okolí.
    let flat_n = normalize(mix(n, vec3f(0.0, 1.0, 0.0), clamp(dist / 900.0, 0.0, 0.55)));
    var r = reflect(-v, flat_n);
    r = normalize(vec3f(r.x, abs(r.y) + 0.004, r.z));
    let fres = 0.02 + 0.80 * pow(1.0 - max(dot(flat_n, v), 0.0), 5.0);
    var refl = sky(r, false);
    if (fres > 0.035) {
        let m = mirror(w + vec3f(0.0, 0.05, 0.0), r, fract(dot(i.clip.xy, vec2f(0.7548, 0.5698))));
        refl = mix(refl, m.rgb, m.w);
    }
    c = mix(c, refl, fres);
    let sh = shadow_at(w, vec3f(0.0, 1.0, 0.0), dist);
    let glint = pow(max(dot(n, normalize(g.sun_dir.xyz + v)), 0.0), mix(1400.0, 420.0, smoothstep(10.0, 220.0, dist)));
    c += sun * min(glint * 4.0, 2.2) * sh * (1.0 - g.weather.x) * smoothstep(0.0, 1.0, deepness + 0.2);

    // Pěna u břehu, kolem kůlů a na hřebenech větších vln.
    let t = g.sea.z;
    let spray = noise(vec3f(w.xz * 0.9 + bend * 2.0, t * 0.5)) * 0.6 + noise(vec3f(w.xz * 2.7 - t * 0.2, t * 0.9)) * 0.4;
    let band = 0.5 + 0.5 * sin(deepness * 2.6 + t * 1.25 + noise(vec3f(w.xz * 0.08, 1.0)) * 6.0);
    // Na svislých věcech (postava, kůl) jen tenký proužek.
    var foam = smoothstep(mix(0.35, 2.1, smoothstep(0.1, 0.5, up)), 0.05, deepness) * smoothstep(0.42, 0.72, spray + band * 0.24) * smoothstep(320.0, 160.0, dist);
    if (i.kind.x > 0.5) { foam += smoothstep(0.62, 1.0, (w.y - g.sea.x) / max(g.sea.y, 0.01)) * smoothstep(0.7, 2.4, g.sea.y) * smoothstep(0.45, 0.7, spray); }
    c = mix(c, vec3f(0.92, 0.96, 1.0) * (g.ambient.rgb * 0.8 + sun * 0.75 * mix(0.35, 1.0, sh) * max(g.sun_dir.y, 0.25)), clamp(foam, 0.0, 1.0) * 0.78);
    // U samé čáry vody se hladina ztratí beze švu.
    c = mix(textureSampleLevel(behind, edge, uv, 0.0).rgb, c, smoothstep(0.0, 0.14, deepness));
    return vec4f(fogged(c, w), 1.0);
}
