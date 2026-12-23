// Povrch terénu a stébla trávy (za common.wgsl).

@group(2) @binding(0) var tex_color: texture_2d_array<f32>;   // a = výška
@group(2) @binding(1) var tex_detail: texture_2d_array<f32>;  // xy normála, z drsnost, w zastínění
@group(2) @binding(2) var tex_smp: sampler;

struct LIn {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) m0: vec4f,  // tráva, skála, hlína, písek
    @location(3) m1: vec4f,  // sníh, led, beton, láva
};
struct LOut {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) m0: vec4f,
    @location(3) m1: vec4f,
};
@vertex fn vs_land(i: LIn) -> LOut {
    return LOut(g.vp * vec4f(i.pos, 1.0), i.pos, i.normal, i.m0, i.m1);
}
@vertex fn vs_land_shadow0(i: LIn) -> @builtin(position) vec4f { return g.light_vp[0] * vec4f(i.pos, 1.0); }
@vertex fn vs_land_shadow1(i: LIn) -> @builtin(position) vec4f { return g.light_vp[1] * vec4f(i.pos, 1.0); }
@vertex fn vs_land_shadow2(i: LIn) -> @builtin(position) vec4f { return g.light_vp[2] * vec4f(i.pos, 1.0); }

struct Tex { color: vec4f, bend: vec3f, rough: f32, ao: f32 };
// Textura promítnutá ze tří stran, takže se na útesech netahá.
fn project(l: i32, p: vec3f, b: vec3f, dx: vec3f, dy: vec3f) -> Tex {
    var t = Tex(vec4f(0.0), vec3f(0.0), 0.0, 0.0);
    if (b.x > 0.01) {
        let c = textureSampleGrad(tex_color, tex_smp, p.zy, l, dx.zy, dy.zy);
        let d = textureSampleGrad(tex_detail, tex_smp, p.zy, l, dx.zy, dy.zy);
        t.color += c * b.x; t.bend += vec3f(0.0, d.y * 2.0 - 1.0, d.x * 2.0 - 1.0) * b.x; t.rough += d.z * b.x; t.ao += d.w * b.x;
    }
    if (b.y > 0.01) {
        let c = textureSampleGrad(tex_color, tex_smp, p.xz, l, dx.xz, dy.xz);
        let d = textureSampleGrad(tex_detail, tex_smp, p.xz, l, dx.xz, dy.xz);
        t.color += c * b.y; t.bend += vec3f(d.x * 2.0 - 1.0, 0.0, d.y * 2.0 - 1.0) * b.y; t.rough += d.z * b.y; t.ao += d.w * b.y;
    }
    if (b.z > 0.01) {
        let c = textureSampleGrad(tex_color, tex_smp, p.xy, l, dx.xy, dy.xy);
        let d = textureSampleGrad(tex_detail, tex_smp, p.xy, l, dx.xy, dy.xy);
        t.color += c * b.z; t.bend += vec3f(d.x * 2.0 - 1.0, d.y * 2.0 - 1.0, 0.0) * b.z; t.rough += d.z * b.z; t.ao += d.w * b.z;
    }
    return t;
}
// Velké světlejší a tmavší skvrny, stejné pro zem i stébla.
fn patchy(w: vec3f) -> f32 { return 0.74 + 0.52 * noise(w * 0.021 + 3.0) + 0.16 * (noise(w * 0.13) - 0.5); }

@fragment fn fs_land(i: LOut) -> @location(0) vec4f {
    let w = i.world;
    let n0 = normalize(i.normal);
    let dx = dpdx(w);
    let dy = dpdy(w);
    var flat_n = normalize(cross(dy, dx));
    flat_n *= select(-1.0, 1.0, dot(flat_n, n0) > 0.0);
    let dist = distance(w, g.cam.xyz);

    var m = array<f32, 8>(i.m0.x, i.m0.y, i.m0.z, i.m0.w, i.m1.x, i.m1.y, i.m1.z, i.m1.w);
    // Na strmých místech se tráva neudrží a vykoukne hlína.
    let rough_edge = noise(w * 0.55) - 0.5;
    let bare = smoothstep(0.80, 0.62, n0.y + rough_edge * 0.22);
    m[2] += m[0] * bare;
    m[0] *= 1.0 - bare;

    var b = pow(abs(n0), vec3f(5.0));
    b /= b.x + b.y + b.z;
    var col = vec3f(0.0); var bend = vec3f(0.0); var rough = 0.0; var ao = 0.0; var sum = 0.0; var glow = vec3f(0.0); var stone = 0.0;
    for (var k = 0; k < 8; k++) {
        let e = m[k] * (1.0 - m[k]) * 4.0;
        let a = m[k] + e * (noise(w * 0.9 + f32(k) * 13.0) - 0.5) * 0.5;
        if (a < 0.02) { continue; }
        let s = select(1.0 / 17.0, 1.0 / 30.0, k == 1);
        let t = project(k, w * s, b, dx * s, dy * s);
        // V dálce se přimíchá větší měřítko, aby nebylo vidět opakování.
        let far = smoothstep(35.0, 190.0, dist) * 0.65;
        var c = t.color.rgb;
        if (far > 0.0) { c = mix(c, project(k, w * s * 0.19, b, dx * s * 0.19, dy * s * 0.19).color.rgb, far); }
        // Zblízka se přidá jemná struktura, která by z dálky jen zrnila.
        let near = smoothstep(58.0, 14.0, dist);
        var bump = t.bend;
        if (near > 0.0 && k != 0) {
            let q = project(k, w * s * 4.3 + 0.37, b, dx * s * 4.3, dy * s * 4.3);
            c *= mix(1.0, 0.55 + 0.9 * q.color.a, near);
            bump += q.bend * near * 0.7;
        }
        // Vyšší místa jednoho materiálu prorůstají druhým.
        let q = pow(a * (0.30 + t.color.a), 3.0);
        col += c * q; bend += bump * q; rough += t.rough * q; ao += t.ao * q; sum += q;
        if (k == 1) { stone += q; }
        if (k == 7) { glow += mix(vec3f(5.5, 1.5, 0.16), vec3f(1.4, 0.10, 0.0), smoothstep(0.0, 0.32, t.color.a)) * smoothstep(0.42, 0.10, t.color.a) * (0.75 + 0.25 * sin(g.cam.w * 0.9 + noise(w * 0.2) * 9.0)) * q; }
    }
    let inv = 1.0 / max(sum, 1e-6);
    col *= inv * patchy(w); bend *= inv; rough *= inv; ao *= inv; stone *= inv;
    // Skála drží ostré hrany, ostatní povrch je oblý.
    let base = normalize(mix(n0, flat_n, stone * 0.8));
    let n = normalize(base + bend * 0.85);
    // Mokrý pruh u hladiny.
    if (g.sea.w > 0.5) {
        let damp = smoothstep(1.5, -0.2, w.y - g.sea.x - waves(w.xz).x + rough_edge * 1.4) * step(g.sea.x - 12.0, w.y);
        col *= mix(1.0, 0.52, damp);
        rough = mix(rough, 0.30, damp);
    }
    // Na horké lávě se sníh neudrží.
    var k = Skin(col, n, rough);
    if (m[7] < 0.3) { k = weathered(w, n, base, col, rough); }
    return vec4f(fogged(lit(w, k.n, n0, k.albedo, k.rough, ao) + glow * inv, w), 1.0);
}

// ── Tráva ──
struct GIn {
    @builtin(vertex_index) v: u32,
    @location(0) at: vec3f,
    @location(1) rnd: vec4f,
    @location(2) normal: vec4f,
};
struct GOut {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) tone: vec2f,   // x = výška na stéble, y = odstín
};
const GRASS_FAR: f32 = 112.0;
@vertex fn vs_grass(i: GIn) -> GOut {
    var tri = array<u32, 9>(0u, 1u, 2u, 1u, 3u, 2u, 2u, 3u, 4u);
    let blade = i.v / 9u;
    let c = tri[i.v % 9u];
    let r = fract(i.rnd * (1.0 + f32(blade) * 1.618) + f32(blade) * vec4f(0.37, 0.61, 0.13, 0.83));
    let dist = distance(i.at, g.cam.xyz);
    // Dál od kamery trsů ubývá a zbylé se zkracují.
    var size = 1.0 - smoothstep(GRASS_FAR * 0.55, GRASS_FAR, dist + i.rnd.w * 30.0);
    if (g.sea.w > 0.5) { size *= smoothstep(0.7, 2.6, i.at.y - g.sea.x); }
    let h = select(select(1.0, 0.55, c < 4u), 0.0, c < 2u);
    let side = select(1.0, -1.0, c == 0u || c == 2u) * select(1.0, 0.0, c == 4u);
    let yaw = r.x * 6.2831853;
    let dir = vec3f(cos(yaw), 0.0, sin(yaw));
    let tall = (0.55 + 0.9 * r.y) * (0.65 + 0.7 * i.rnd.z) * size;
    let gust = sin(g.cam.w * 1.7 + i.at.x * 0.11 + i.at.z * 0.07) * 0.5 + sin(g.cam.w * 3.9 + i.at.x * 0.31 - i.at.z * 0.23 + r.z * 4.0) * 0.22;
    // Vítr stébla ohne po směru a víc jimi cuchá.
    let blow = length(g.wind.xy);
    let along = mix(vec3f(0.8, 0.0, 0.5), vec3f(g.wind.x, 0.0, g.wind.y) / max(blow, 1e-3), clamp(blow / 6.0, 0.0, 1.0));
    let lean = (vec3f(-dir.z, 0.0, dir.x) * (0.25 + 0.55 * r.w) + along * (gust * (0.42 + min(blow, 45.0) * 0.012) + min(blow, 45.0) * 0.022)) * h * h * tall;
    var p = i.at + vec3f(r.z - 0.5, 0.0, r.w - 0.5) * 1.5;
    p -= vec3f(0.0, dot(vec3f(r.z - 0.5, 0.0, r.w - 0.5) * 1.5, i.normal.xyz) / max(i.normal.y, 0.4) + 0.08, 0.0);
    p += vec3f(0.0, h * tall, 0.0) + lean + dir * side * mix(0.085, 0.055, h) * (1.0 + dist * 0.018);
    var o: GOut;
    o.clip = g.vp * vec4f(p, 1.0);
    if (size < 0.03) { o.clip = vec4f(0.0, 0.0, -1.0, 1.0); }
    o.world = p;
    o.normal = normalize(i.normal.xyz + lean * 0.35 + dir * side * 0.3);
    o.tone = vec2f(h, r.y);
    return o;
}
@fragment fn fs_grass(i: GOut) -> @location(0) vec4f {
    let root = vec3f(0.038, 0.090, 0.015);
    let tip = mix(vec3f(0.190, 0.375, 0.050), vec3f(0.315, 0.395, 0.085), i.tone.y * i.tone.y);
    var c = mix(root, tip, i.tone.x * 0.85 + 0.15) * patchy(i.world);
    if (g.weather.z > 0.01) { c = mix(c, vec3f(0.95, 0.93, 0.90), smoothstep(0.15, 0.95, g.weather.z * 1.2 - 0.35 * noise(i.world * 0.75)) * (0.35 + 0.65 * i.tone.x) * open_sky(i.world + vec3f(0.0, 0.3, 0.0))); }
    return vec4f(fogged(lit(i.world, normalize(i.normal), normalize(i.normal), c, 0.78, 0.55 + 0.45 * i.tone.x), i.world), 1.0);
}
