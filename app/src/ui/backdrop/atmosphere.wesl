import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> viewport: vec4<f32>;

@group(constants::MATERIAL_BIND_GROUP) @binding(1)
var<uniform> motion: vec4<f32>;

// Deterministic cell variation keeps the scenery stable as the pointer moves.
fn hash(point: vec2<f32>) -> f32 {
    return fract(sin(dot(point, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn noise(point: vec2<f32>) -> f32 {
    let cell = floor(point);
    let fraction = fract(point);
    let t = fraction * fraction * (3.0 - 2.0 * fraction);

    let top = mix(hash(cell), hash(cell + vec2<f32>(1.0, 0.0)), t.x);
    let bottom = mix(
        hash(cell + vec2<f32>(0.0, 1.0)),
        hash(cell + vec2<f32>(1.0, 1.0)),
        t.x,
    );

    return mix(top, bottom, t.y);
}

// Each dust cell has one offset Gaussian mote; spacing and radius are in pixels.
fn dust(pixel: vec2<f32>, spacing: f32, seed: f32, radius: f32) -> f32 {
    let cell = floor(pixel / spacing);
    let local = fract(pixel / spacing);
    let center = vec2<f32>(hash(cell + seed), hash(cell + seed + 71.0)) * 0.7 + 0.15;
    let delta = (local - center) * spacing;

    return exp(-dot(delta, delta) / radius) * step(0.3, hash(cell + seed + 19.0));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let size = max(viewport.xy, vec2<f32>(1.0));
    let aspect = size.x / size.y;
    let far = motion.xy;
    let near = motion.zw;

    // Aspect-correct, low-frequency clouds create depth without obvious tiling.
    let cloud_uv = uv * vec2<f32>(aspect, 1.0) + far * 0.018;
    let cloud = noise(cloud_uv * 2.0 + 31.0) * 0.65
        + noise(cloud_uv * 4.0 + 83.0) * 0.35;

    let light_center = vec2<f32>(0.46, 0.40) + near * vec2<f32>(60.0, 35.0) / size;
    let light_delta = (uv - light_center) * vec2<f32>(aspect * 0.65, 1.4);
    let light = exp(-dot(light_delta, light_delta) * 2.6);
    let haze_delta = (uv - vec2<f32>(0.62, 0.58) + far * 0.02) * vec2<f32>(aspect * 0.45, 1.1);
    let haze = exp(-dot(haze_delta, haze_delta) * 2.0) * cloud;

    let pixel = uv * size;
    let distant = dust(pixel + far * vec2<f32>(6.0, 4.0), 23.0, 3.0, 0.35);
    let close = dust(pixel + near * vec2<f32>(22.0, 14.0), 43.0, 17.0, 0.8);

    // Keep the perimeter dark and the field readable through the atmosphere.
    let edge = (uv - 0.5) * vec2<f32>(1.15, 1.4);
    let vignette = 1.0 - smoothstep(0.25, 0.95, length(edge)) * 0.65;

    // Linear-light colors give the dark violet haze a soft, low-contrast glow.
    var color = vec3<f32>(0.0020, 0.0017, 0.0030);
    color += vec3<f32>(0.0060, 0.0040, 0.0100) * haze;
    color += vec3<f32>(0.0040, 0.0030, 0.0060) * light;
    color += vec3<f32>(0.32, 0.27, 0.42)
        * (distant * 0.025 + close * 0.04)
        * (0.5 + light * 0.5);

    return vec4<f32>(color * vignette, 1.0);
}
