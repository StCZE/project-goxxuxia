// Záře (bloom) a převod do zobrazitelného rozsahu.
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var glow: texture_2d<f32>;

struct V { @builtin(position) clip: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    var o: V;
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    o.clip = vec4f(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2f(p.x, 1.0 - p.y);
    return o;
}
fn tap(uv: vec2f, o: vec2f) -> vec3f { return min(textureSampleLevel(src, smp, uv + o, 0.0).rgb, vec3f(12.0)); }
fn box4(uv: vec2f, r: f32) -> vec3f {
    let t = r / vec2f(textureDimensions(src));
    return (tap(uv, vec2f(-t.x, -t.y)) + tap(uv, vec2f(t.x, -t.y)) + tap(uv, vec2f(-t.x, t.y)) + tap(uv, t)) * 0.25;
}
@fragment fn fs_bright(i: V) -> @location(0) vec4f {
    let c = box4(i.uv, 1.0);
    let l = max(c.r, max(c.g, c.b));
    return vec4f(c * smoothstep(0.95, 1.6, l), 1.0);
}
@fragment fn fs_down(i: V) -> @location(0) vec4f { return vec4f(box4(i.uv, 1.0), 1.0); }
@fragment fn fs_up(i: V) -> @location(0) vec4f { return vec4f(box4(i.uv, 1.0) * 0.8, 1.0); }

@fragment fn fs_tone(i: V) -> @location(0) vec4f {
    var c = textureSampleLevel(src, smp, i.uv, 0.0).rgb + textureSampleLevel(glow, smp, i.uv, 0.0).rgb * 0.35;
    // Měkké stlačení jen nejsvětlejších tónů, ať barvy kostek zůstanou syté.
    c = select(c, 0.75 + 0.25 * (1.0 - exp(-(c - 0.75) / 0.25)), c > vec3f(0.75));
    c = select(1.055 * pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c < vec3f(0.0031308));
    return vec4f(c, 1.0);
}
