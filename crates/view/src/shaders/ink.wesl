import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::position_world_to_clip;

struct Ink {
    sun: vec4<f32>,
    light: vec4<f32>,
    shade: vec4<f32>,
    fog: vec4<f32>,
    rim: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ink: Ink;

struct Corner {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(5) color: vec4<f32>,
}

struct Point {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
}

@vertex
fn vertex(corner: Corner) -> Point {
    let place = mesh_functions::get_world_from_local(corner.instance);
    var point: Point;
    point.world = (place * vec4(corner.position, 1.0)).xyz;
    point.normal = mesh_functions::mesh_normal_local_to_world(corner.normal, corner.instance);
    point.color = corner.color;
    point.clip = position_world_to_clip(point.world);
    return point;
}

fn cut(edge: f32, value: f32) -> f32 {
    let soft = max(fwidth(value), 0.01);
    return smoothstep(edge - soft, edge + soft, value);
}

@if(FADES)
fn grain(spot: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(floor(spot), vec2(0.06711056, 0.00583715))));
}

@fragment
fn fragment(point: Point) -> @location(0) vec4<f32> {
    let normal = normalize(point.normal);
    let to_eye = view.world_position - point.world;
    let away = length(to_eye);
    @if(FADES) {
        if smoothstep(4.0, 6.4, away) <= grain(point.clip.xy) {
            discard;
        }
    }
    let facing = dot(normal, ink.sun.xyz);
    let lit = cut(0.02, facing) * 0.62 + cut(0.55, facing) * 0.38;
    let sky = normal.y * 0.5 + 0.5;
    let shade = ink.shade.rgb * (0.72 + 0.42 * sky);
    var color = point.color.rgb * mix(shade, ink.light.rgb, lit);
    let rim = cut(0.62, 1.0 - dot(normal, to_eye / away)) * cut(-0.25, facing) * step(0.02, sky);
    color = mix(color, color * 1.18 + ink.rim.rgb * ink.rim.a, rim * ink.sun.w);
    color = mix(color, point.color.rgb * 1.15, point.color.a);
    let haze = 1.0 - exp(-pow(away * ink.fog.a, 1.6));
    let low = clamp(1.0 - point.world.y * 0.006, 0.35, 1.0);
    color = mix(color, ink.fog.rgb, haze * low * (1.0 - point.color.a * 0.6));
    return vec4(color, 1.0);
}
