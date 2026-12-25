#import bevy_sprite::mesh2d_vertex_output::VertexOutput

struct FrostUniforms {
    // x = elapsed time (seconds)
    // y = exterior frost intensity (0.0 indoors .. 1.0 outdoors)
    // z = viewport aspect ratio (width / height)
    // w = active warm spot count (0..=8)
    params: vec4<f32>,
    // x = cold veil strength (full-screen cold layer)
    // y = snow density multiplier
    // z = wind travel angle (radians)
    // w = wind speed multiplier
    extras: vec4<f32>,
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

// Cheap two-octave noise used for domain warping (keeps the main fbm at 4 octaves)
fn warp_noise(p: vec2<f32>) -> f32 {
    let n1 = value_noise(p);
    let n2 = value_noise(p * 2.13 + vec2<f32>(4.7, 9.1));
    return n1 * 0.65 + n2 * 0.35;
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

    // Wind tuning: Rust sends the slow base angle/speed gust envelope,
    // the shader adds spatial gusts and faster directional wobble on top.
    let veil_strength = clamp(u.extras.x, 0.0, 2.0);
    let snow_density = clamp(u.extras.y, 0.0, 2.0);
    let wind_angle = u.extras.z + 0.10 * sin(time * 0.071) + 0.05 * sin(time * 0.167);
    let wind_speed = max(u.extras.w, 0.0);
    let wind_dir = vec2<f32>(cos(wind_angle), sin(wind_angle));

    // 1. Elliptical edge distance, gently breathing and boosted at corners
    let centered = (uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let edge_dist = length(vec2<f32>(centered.x * 1.02, centered.y * 1.06));
    let breath = sin(time * 0.42 + (uv.x + uv.y) * 1.5);
    let base_vignette = smoothstep(0.60 + 0.04 * breath, 1.40, edge_dist);

    // 2. Crystalline frost dendrites hugging the screen perimeter,
    //    domain-warped so tendrils curl organically instead of tiling
    let crystal_p = vec2<f32>(uv.x * aspect, uv.y) * 9.5;
    let warp = vec2<f32>(
        warp_noise(crystal_p * 0.9 + vec2<f32>(0.0, time * 0.05)),
        warp_noise(crystal_p * 0.9 + vec2<f32>(5.2, 1.3) - vec2<f32>(time * 0.04, 0.0)),
    );
    let warped_p = crystal_p + 1.5 * warp;
    let frost_noise = frost_fbm(warped_p);
    let fine_crystal = frost_fbm(warped_p * 2.3 + vec2<f32>(11.3, -4.7));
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

    // ---- LAYER 1: the cold layer ----
    // A full-screen glacial veil with slowly breathing drifting mist that tints
    // the whole render cold; deepens into cold shadow-blue toward the corners
    // and melts away around every warm light source.
    let mist = value_noise(vec2<f32>(uv.x * aspect, uv.y) * 2.8 + wind_dir * (time * 0.05));
    let mist_fine = value_noise(vec2<f32>(uv.x * aspect, uv.y) * 5.7 - wind_dir * (time * 0.04));
    let breathe = 0.86 + 0.14 * sin(time * 0.33 + mist * 4.0);
    let veil_edge = smoothstep(0.50, 1.42, edge_dist);
    var veil_alpha = veil_strength * 0.13 * breathe * (0.72 + 0.5 * mist_fine);
    veil_alpha += veil_strength * 0.10 * veil_edge * (0.8 + 0.4 * mist);
    veil_alpha *= 1.0 - clamp(warmth_cut, 0.0, 1.0);

    let haze_color = vec3<f32>(0.60, 0.76, 0.90);
    let deep_color = vec3<f32>(0.30, 0.45, 0.63);
    var color = mix(haze_color, deep_color, veil_edge);
    var alpha = veil_alpha;

    // ---- LAYER 2: pale ice rime ----
    let rime_color = vec3<f32>(0.88, 0.96, 1.0);
    color = mix(color, rime_color, rime_crust);
    alpha += cooled_frost * 0.40 + rime_crust * 0.26;

    // ---- LAYER 3: twinkling glints on the rime crust ----
    let sparkle_cell = floor(vec2<f32>(uv.x * aspect, uv.y) * 230.0);
    let sparkle_rand = hash21(sparkle_cell);
    let twinkle = sin(time * (1.5 + 5.0 * hash21(sparkle_cell + 3.7)) + hash21(sparkle_cell + 9.1) * 6.283);
    let glint = step(0.92, sparkle_rand) * smoothstep(0.55, 1.0, twinkle);
    color = mix(color, vec3<f32>(0.98, 1.0, 1.0), clamp(glint, 0.0, 1.0));
    alpha += glint * rime_crust * 0.30 * (1.0 - warmth_cut);

    // ---- LAYER 4: gust-driven snow ----
    // Two parallax streak layers (far/near) plus drifting, swaying flakes,
    // all gust-modulated by a spatial noise field so squalls sweep the screen.
    let wind_uv = vec2<f32>(uv.x * aspect, uv.y);
    let gust = 0.55 + 0.45 * value_noise(vec2<f32>(time * 0.21, (uv.x + uv.y) * 3.1));
    let streak_coord = vec2<f32>(wind_uv.x * 5.2 + wind_uv.y * 10.5, wind_uv.y * 22.0);
    let wind_shift = wind_dir * (time * 1.45 * wind_speed * gust);

    let streak_n = value_noise(streak_coord + wind_shift);
    let streak_gate = value_noise(wind_uv * 4.5 + wind_shift * 0.55);
    let far_streaks = smoothstep(0.84, 0.97, streak_n) * smoothstep(0.45, 0.85, streak_gate) * 0.16;

    let near_n = value_noise(streak_coord * 1.9 + wind_shift * 1.8 + vec2<f32>(3.7, 7.7));
    let near_gate = value_noise(wind_uv * 6.1 + wind_shift * 1.4 + vec2<f32>(9.9, 1.1));
    let near_streaks = smoothstep(0.86, 0.98, near_n) * smoothstep(0.50, 0.90, near_gate) * 0.20;

    let flake_offset = wind_uv + wind_dir * (time * 0.24 * wind_speed);
    let flake_cell = floor(flake_offset * 26.0);
    let flake_f = fract(flake_offset * 26.0);
    let flake_rand = hash21(flake_cell);
    var flake_pos = vec2<f32>(hash21(flake_cell + 17.0), hash21(flake_cell + 31.0)) * 0.7 + 0.15;
    flake_pos.x += 0.16 * sin(time * (0.8 + flake_rand * 1.7) + flake_rand * 6.283);
    let flake_d = length(flake_f - flake_pos);
    let big_flake = flake_rand > 0.94;
    let flake_size = select(0.05, 0.12, big_flake);
    let flake_alpha = (1.0 - smoothstep(flake_size * 0.30, flake_size, flake_d))
        * select(0.20, 0.34, big_flake);
    let flake = select(0.0, flake_alpha, flake_rand > 0.82) * snow_density;

    let snow_alpha = (far_streaks + near_streaks) * gust * snow_density * (1.0 - warmth_cut * 0.65)
        + flake * (1.0 - warmth_cut * 0.65);
    color = mix(color, vec3<f32>(0.93, 0.98, 1.0), clamp(snow_alpha * 1.6, 0.0, 1.0));
    alpha += snow_alpha;

    // ---- LAYER 5: delicate warm amber kiss around hearth/brazier/lantern zones ----
    let warm_color = vec3<f32>(1.0, 0.68, 0.28);
    let glow_a = clamp(warm_glow, 0.0, 0.16);
    color = mix(color, warm_color, clamp(glow_a / max(alpha + glow_a, 0.001), 0.0, 1.0));
    alpha += glow_a;

    return vec4<f32>(color, clamp(alpha * intensity, 0.0, 0.86));
}
