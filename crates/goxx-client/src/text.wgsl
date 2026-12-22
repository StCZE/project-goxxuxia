// Nápisy na stěnách dílů. Písmena jsou z atlasu egui (uv v texelech).

struct Globals { vp: mat4x4f };
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var atlas: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

struct V { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) color: vec4f };
@vertex fn vs_text(@location(0) p: vec3f, @location(1) uv: vec2f, @location(2) color: vec4f) -> V {
    var o: V;
    o.clip = g.vp * vec4f(p, 1.0);
    o.uv = uv;
    o.color = color;
    return o;
}
@fragment fn fs_text(i: V) -> @location(0) vec4f {
    // Atlas nemá zmenšené úrovně, proto se plocha pixelu vzorkuje 4×4.
    let uv = i.uv / vec2f(textureDimensions(atlas));
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    var c = vec4f(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            c += textureSampleLevel(atlas, smp, uv + dx * (f32(x) - 1.5) * 0.25 + dy * (f32(y) - 1.5) * 0.25, 0.0);
        }
    }
    c /= 16.0;
    return vec4f(i.color.rgb, i.color.a * c.a);
}
