import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::position_world_to_clip;

struct Water {
    waves: array<vec4<f32>, 6>,
    sharpness: array<vec4<f32>, 2>,
    packet_frames: array<vec4<f32>, 6>,
    packet_shapes: array<vec4<f32>, 6>,
    calm: vec4<f32>,
    shore: vec4<f32>,
    foam_map: vec4<f32>,
    drift: vec4<f32>,
    clock: vec4<f32>,
    deep: vec4<f32>,
    middle: vec4<f32>,
    bright: vec4<f32>,
    crest: vec4<f32>,
    foam: vec4<f32>,
    glint: vec4<f32>,
    horizon: vec4<f32>,
    zenith: vec4<f32>,
    fog: vec4<f32>,
    sun: vec4<f32>,
    charge: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> water: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var calm_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var shore_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var shore_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var foam_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var ripple_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var ripple_sampler: sampler;

struct Surface {
    height: f32,
    slope: vec2<f32>,
}

fn calm_at(at: vec2<f32>) -> vec3<f32> {
    let last = vec2<f32>(textureDimensions(calm_map)) - 1.0;
    let cell = (at - water.calm.xy) * water.calm.z;
    let inside = clamp(cell, vec2(0.0), last);
    let low = min(floor(inside), max(last - 1.0, vec2(0.0)));
    let t = inside - low;
    let a = vec2<i32>(low);
    let b = min(a + 1, vec2<i32>(last));
    let nw = textureLoad(calm_map, a, 0).r;
    let ne = textureLoad(calm_map, vec2(b.x, a.y), 0).r;
    let sw = textureLoad(calm_map, vec2(a.x, b.y), 0).r;
    let se = textureLoad(calm_map, b, 0).r;
    let north = mix(nw, ne, t.x);
    let south = mix(sw, se, t.x);
    let free = step(abs(cell - inside), vec2(0.0));
    let slope = vec2(mix(ne - nw, se - sw, t.y), south - north) * free * water.calm.z;
    return vec3(mix(north, south, t.y), slope);
}

fn bump(t: f32) -> vec2<f32> {
    let inside = max(0.0, 1.0 - t * t);
    return vec2(inside * inside, -4.0 * t * inside);
}

fn swell(wave: vec4<f32>, sharp: f32, at: vec2<f32>) -> vec3<f32> {
    let phase = dot(wave.xy, at) - wave.z;
    let lifted = max((sin(phase) + 1.0) * 0.5, 1e-5);
    let peak = pow(lifted, sharp);
    return vec3(2.0 * peak - 1.0, wave.xy * sharp * peak / lifted * cos(phase)) * wave.w;
}

fn wake(frame: vec4<f32>, shape: vec4<f32>, at: vec2<f32>) -> vec3<f32> {
    let across = vec2(frame.w, -frame.z);
    let q = at - frame.xy;
    let u = dot(q, frame.zw);
    let v = dot(q, across);
    let along = bump(u * shape.z);
    let aside = bump(v * shape.w);
    let turn = shape.y * u;
    let du = aside.x * (cos(turn) * along.y * shape.z - shape.y * sin(turn) * along.x);
    let dv = cos(turn) * along.x * aside.y * shape.w;
    return vec3(cos(turn) * along.x * aside.x, frame.zw * du + across * dv) * shape.x;
}

fn surface(at: vec2<f32>) -> Surface {
    let swells = swell(water.waves[0], water.sharpness[0].x, at)
        + swell(water.waves[1], water.sharpness[0].y, at)
        + swell(water.waves[2], water.sharpness[0].z, at)
        + swell(water.waves[3], water.sharpness[0].w, at)
        + swell(water.waves[4], water.sharpness[1].x, at)
        + swell(water.waves[5], water.sharpness[1].y, at);
    let calm = calm_at(at);
    let wakes = wake(water.packet_frames[0], water.packet_shapes[0], at)
        + wake(water.packet_frames[1], water.packet_shapes[1], at)
        + wake(water.packet_frames[2], water.packet_shapes[2], at)
        + wake(water.packet_frames[3], water.packet_shapes[3], at)
        + wake(water.packet_frames[4], water.packet_shapes[4], at)
        + wake(water.packet_frames[5], water.packet_shapes[5], at);
    let height = swells.x * calm.x + wakes.x;
    let slope = swells.yz * calm.x + swells.x * calm.yz + wakes.yz;
    return Surface(height, slope);
}

struct Corner {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
}

struct Point {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) slope: vec2<f32>,
}

@vertex
fn vertex(corner: Corner) -> Point {
    let place = mesh_functions::get_world_from_local(corner.instance);
    let flat_world = (place * vec4(corner.position, 1.0)).xyz;
    let away = distance(flat_world.xz, view.world_position.xz);
    let keep = 1.0 - smoothstep(230.0, 380.0, away);
    let here = surface(flat_world.xz);
    var point: Point;
    point.world = vec3(flat_world.x, here.height * keep, flat_world.z);
    point.slope = here.slope * keep;
    point.clip = position_world_to_clip(point.world);
    return point;
}

fn cut(edge: f32, value: f32, soft: f32) -> f32 {
    return smoothstep(edge - soft, edge + soft, value);
}

@fragment
fn fragment(point: Point) -> @location(0) vec4<f32> {
    let at = point.world.xz;
    let to_eye = view.world_position - point.world;
    let away = length(to_eye);
    let eye = to_eye / away;

    let broad = textureSample(ripple_map, ripple_sampler, at * 0.041 + water.drift.xy);
    let fine = textureSample(ripple_map, ripple_sampler, at.yx * 0.113 + water.drift.zw);
    let near = exp(-away * 0.011);
    let ripple = (broad.rg - 0.5) * 0.55 + (fine.rg - 0.5) * 0.5 * near;
    let slope = point.slope + ripple * (0.35 + 0.65 * near);
    let normal = normalize(vec3(-slope.x, 1.0, -slope.y));

    let toward = -dot(point.slope, normalize(water.sun.xz + vec2(1e-4)));
    let grazing = 1.0 - max(dot(normal, eye), 0.0);
    let mirror = grazing * grazing * grazing;
    let tone = 0.30 + point.world.y * water.clock.y + toward * 0.55 + (broad.b - 0.5) * 0.34
        + (fine.b - 0.5) * 0.20 * near + mirror * 0.28;
    let soft = max(fwidth(tone) * 0.8, 0.004);
    var color = mix(water.deep.rgb, water.middle.rgb, cut(0.30, tone, soft));
    color = mix(color, water.bright.rgb, cut(0.56, tone, soft));
    color = mix(color, water.crest.rgb, cut(0.86, tone, soft));

    let sky = mix(water.horizon.rgb, water.zenith.rgb, clamp(reflect(-eye, normal).y * 1.6, 0.0, 1.0));
    color = mix(color, sky, cut(0.42, mirror, 0.16) * 0.55);

    let shore_uv = (at - water.shore.xy) * water.shore.zw;
    let shore = (0.5 - textureSample(shore_map, shore_sampler, shore_uv).r) * 32.0;
    let shallow = 1.0 - smoothstep(0.0, 5.5, shore);
    color = mix(color, mix(water.bright.rgb, water.crest.rgb, 0.35), shallow * 0.45 * water.clock.w);

    let marks = textureSample(foam_map, ripple_sampler, at * water.foam_map.x);
    let within = 1.0 - smoothstep(water.foam_map.y * 0.8, water.foam_map.y, distance(at, water.foam_map.zw));
    color *= 1.0 - 0.55 * smoothstep(0.1, 0.7, marks.g * within);

    let lace = broad.a * 0.6 + fine.a * 0.4;
    let lap = sin(shore * 2.1 + water.clock.x + broad.b * 5.0) * 0.5 + 0.5;
    let beach = (1.0 - smoothstep(0.0, 3.4, shore)) * (0.35 + 0.65 * lap) + (1.0 - smoothstep(0.15, 0.6, shore));
    let steep = length(point.slope);
    let breaking = smoothstep(0.30, 0.62, steep) * smoothstep(0.35, 1.4, point.world.y * 1.6);
    let froth = max(max(marks.r * within * 1.25, beach), breaking * 0.9);
    let edge = 1.02 - froth;
    let foam_soft = max(fwidth(lace - edge) * 0.8, 0.01);
    let foam = cut(0.0, lace - edge, foam_soft) * step(0.02, froth);
    let foam_color = mix(water.foam.rgb, water.charge.rgb, marks.b * within);
    color = mix(color, foam_color, foam);

    let half_way = normalize(eye + water.sun.xyz);
    let sharp_normal = normalize(vec3(-slope.x * 1.4, 1.0, -slope.y * 1.4));
    let shine = pow(max(dot(sharp_normal, half_way), 0.0), 90.0) * water.sun.w;
    let glint = cut(0.42, shine * (0.55 + fine.a), max(fwidth(shine) * 0.7, 0.03));
    color = mix(color, water.glint.rgb, glint * (1.0 - foam));

    let haze = 1.0 - exp(-pow(away * water.fog.a, 1.6));
    color = mix(color, water.fog.rgb, haze);
    return vec4(color, 1.0);
}
