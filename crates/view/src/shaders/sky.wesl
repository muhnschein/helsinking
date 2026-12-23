import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::view;

struct Sky {
    bands: array<vec4<f32>, 4>,
    fog: vec4<f32>,
    sun: vec4<f32>,
    disc: vec4<f32>,
    clock: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var ripple_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var ripple_sampler: sampler;

struct Corner {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
}

struct Point {
    @builtin(position) clip: vec4<f32>,
    @location(0) ray: vec3<f32>,
}

@vertex
fn vertex(corner: Corner) -> Point {
    var point: Point;
    point.ray = corner.position;
    let clip = view.clip_from_world * vec4(view.world_position + corner.position, 1.0);
    point.clip = vec4(clip.xy, 0.0, clip.w);
    return point;
}

fn cut(edge: f32, value: f32) -> f32 {
    let soft = max(fwidth(value), 0.0005);
    return smoothstep(edge - soft, edge + soft, value);
}

fn curtain(ray: vec3<f32>, shift: f32, height: f32) -> f32 {
    let around = atan2(ray.x, ray.z) * 0.6366;
    let sway = textureSampleLevel(ripple_map, ripple_sampler, vec2(around * 0.35 + shift, sky.clock.x * 0.35 + shift), 0.0).b;
    let folds = textureSampleLevel(ripple_map, ripple_sampler, vec2(around * 1.7 + sway * 0.5, sky.clock.x + shift), 0.0).b;
    let foot = height + (sway - 0.5) * 0.42;
    let rise = ray.y - foot;
    let body = smoothstep(0.0, 0.015, rise) * (1.0 - smoothstep(0.05, 0.16 + folds * 0.42, rise));
    return body * (0.35 + 0.9 * smoothstep(0.3, 0.75, folds));
}

@fragment
fn fragment(point: Point) -> @location(0) vec4<f32> {
    let ray = normalize(point.ray);
    let toward = dot(ray, sky.sun.xyz);
    let rings = toward * sky.disc.y;
    let level = ray.y - rings * 0.12;
    var color = sky.bands[3].rgb;
    color = mix(color, mix(sky.bands[3].rgb, sky.bands[2].rgb, 0.5), cut(0.035, level));
    color = mix(color, sky.bands[2].rgb, cut(0.085, level));
    color = mix(color, mix(sky.bands[2].rgb, sky.bands[1].rgb, 0.5), cut(0.155, level));
    color = mix(color, sky.bands[1].rgb, cut(0.25, level));
    color = mix(color, mix(sky.bands[1].rgb, sky.bands[0].rgb, 0.5), cut(0.38, level));
    color = mix(color, sky.bands[0].rgb, cut(0.56, level));

    let angle = acos(clamp(toward, -1.0, 1.0));
    let halo = (1.0 - cut(sky.disc.x * 1.55, angle)) * 0.30 + (1.0 - cut(sky.disc.x * 2.3, angle)) * 0.20;
    color = mix(color, sky.disc.w * vec3(1.0, 0.86, 0.55) + (1.0 - sky.disc.w) * vec3(0.75, 0.9, 1.0), halo * sky.disc.z);
    color = mix(color, mix(vec3(0.93, 0.97, 1.0), vec3(1.0, 0.95, 0.78), sky.disc.w), 1.0 - cut(sky.disc.x, angle));

    if sky.clock.y > 0.0 {
        let cell = ray * 90.0;
        let id = floor(cell);
        let spark = fract(sin(dot(id, vec3(12.99, 78.23, 37.72))) * 43758.5);
        let star = step(0.988, spark) * (1.0 - smoothstep(0.10, 0.34, length(fract(cell) - 0.5)));
        color += vec3(0.8, 0.9, 1.0) * star * smoothstep(0.08, 0.3, ray.y);
        let green = curtain(ray, 0.13, 0.30);
        let teal = curtain(ray, 0.57, 0.17) * 0.75;
        let violet = curtain(ray, 0.81, 0.46) * 0.6;
        color += (vec3(0.10, 0.95, 0.48) * green + vec3(0.05, 0.62, 0.62) * teal + vec3(0.42, 0.14, 0.85) * violet)
            * sky.clock.y * smoothstep(0.02, 0.16, ray.y);
    }
    let low = 1.0 - smoothstep(0.0, 0.05, abs(ray.y));
    color = mix(color, sky.fog.rgb, low * sky.fog.a);
    return vec4(color, 1.0);
}
