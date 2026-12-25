#import bevy_sprite::mesh2d_vertex_output::VertexOutput

struct FrostUniforms {
    // x = elapsed time (seconds)
    // y = exterior frost intensity (0.0 indoors .. 1.0 outdoors)
    // z = viewport aspect ratio (width / height)
    // w = active warm spot count (0..=8)
    params: vec4<f32>,
    // xy = screen UV (0..1, top-left origin matching Bevy sprite UV)
    // z  = radius in aspect-corrected UV units
    // w  = melt strength (0..1)
    warm_spots: array<vec4<f32>, 8>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0)
var<uniform> u: FrostUniforms;

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

// Ridged multi-octave crystal noise for dendritic window-frost tendrils
fn frost_fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.55;
    var freq = 1.0;
    var pos = p;
    for (var i = 0; i < 4; i = i + 1) {
        let n = value_noise(pos * freq);
        let ridge = 1.0 - abs(n * 2.0 - 1.0);
        sum += ridge * ridge * amp;
        pos = mat2x2<f32>(0.80, -0.60, 0.60, 0.80) * pos + vec2<f32>(7.1, 3.7);
        freq *= 2.07;
        amp *= 0.48;
    }
    return sum;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let intensity = clamp(u.params.y, 0.0, 1.0);
    if intensity <= 0.002 {
        discard;
    }

    let time = u.params.x;
    let aspect = max(u.params.z, 0.25);
    let uv = in.uv;

    // 1. Elliptical edge distance boosted gently at corners
    let centered = (uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let edge_dist = length(vec2<f32>(centered.x * 1.02, centered.y * 1.06));
    let base_vignette = smoothstep(0.60, 1.38, edge_dist);

    // 2. Crystalline frost dendrites hugging the screen perimeter
    let crystal_p = vec2<f32>(uv.x * aspect, uv.y) * 9.5;
    let frost_noise = frost_fbm(crystal_p);
    let fine_crystal = frost_fbm(crystal_p * 2.4 + vec2<f32>(11.3, -4.7));
    let frost_mask = clamp(
        base_vignette * (0.62 + 0.68 * frost_noise)
            + smoothstep(0.92, 1.44, edge_dist) * fine_crystal * 0.42,
        0.0,
        1.0,
    );

    // 3. Dynamic warm radial clear-zones around braziers, lanterns, windows & spells
    var warmth_cut = 0.0;
    var warm_glow = 0.0;
    let count = min(u32(max(u.params.w, 0.0)), 8u);
    for (var i = 0u; i < 8u; i = i + 1u) {
        if i >= count {
            break;
        }
        let spot = u.warm_spots[i];
        let diff = (uv - spot.xy) * vec2<f32>(aspect, 1.0);
        let d = length(diff);
        let r = max(spot.z, 0.001);
        let falloff = clamp(1.0 - d / r, 0.0, 1.0);
        let cut = falloff * falloff * spot.w;
        warmth_cut = max(warmth_cut, cut);
        warm_glow += pow(falloff, 2.2) * spot.w * 0.14;
    }

    let cooled_frost = frost_mask * (1.0 - clamp(warmth_cut * 0.92, 0.0, 0.94));
    let rime_crust = smoothstep(0.46, 0.95, cooled_frost);

    // 4. Cold atmospheric tint + pale ice rime color
    let cold_tint = vec3<f32>(0.54, 0.78, 0.95);
    let rime_color = vec3<f32>(0.88, 0.96, 1.0);
    var color = mix(cold_tint, rime_color, rime_crust);
    var alpha = cooled_frost * 0.44 + rime_crust * 0.30;

    // 5. Animated diagonal wind-driven snow streaks & drifting frost motes
    let wind_uv = vec2<f32>(uv.x * aspect, uv.y);
    let streak_coord = vec2<f32>(wind_uv.x * 5.2 + wind_uv.y * 10.5, wind_uv.y * 22.0);
    let wind_shift = vec2<f32>(time * 1.15, -time * 0.48);
    let streak_n = value_noise(streak_coord + wind_shift);
    let streak_gate = value_noise(wind_uv * 4.5 + wind_shift * 0.55);
    let streaks = smoothstep(0.84, 0.97, streak_n) * smoothstep(0.45, 0.85, streak_gate) * 0.24;

    let mote_cell = floor((wind_uv + vec2<f32>(time * 0.18, -time * 0.10)) * 28.0);
    let mote_f = fract((wind_uv + vec2<f32>(time * 0.18, -time * 0.10)) * 28.0);
    let mote_rand = hash21(mote_cell);
    let mote_pos = vec2<f32>(hash21(mote_cell + 17.0), hash21(mote_cell + 31.0)) * 0.7 + 0.15;
    let mote_d = length(mote_f - mote_pos);
    let mote = select(0.0, smoothstep(0.11, 0.02, mote_d), mote_rand > 0.86) * 0.34;

    let snow_alpha = (streaks + mote) * (1.0 - warmth_cut * 0.65);
    color = mix(color, vec3<f32>(0.93, 0.98, 1.0), clamp(snow_alpha * 1.6, 0.0, 1.0));
    alpha += snow_alpha;

    // 6. Delicate warm amber kiss around active hearth/brazier/lantern zones
    let warm_color = vec3<f32>(1.0, 0.68, 0.28);
    let glow_a = clamp(warm_glow, 0.0, 0.16);
    color = mix(color, warm_color, clamp(glow_a / max(alpha + glow_a, 0.001), 0.0, 1.0));
    alpha += glow_a;

    return vec4<f32>(color, clamp(alpha * intensity, 0.0, 0.82));
}
