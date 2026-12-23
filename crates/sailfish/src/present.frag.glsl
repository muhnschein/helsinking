#version 300 es
precision mediump float;
uniform mediump sampler2D u_picture;
in highp vec2 v_uv;
out vec4 o_color;
void main() {
    vec3 light = texture(u_picture, v_uv).rgb;
    vec3 low = light * 12.92;
    vec3 high = 1.055 * pow(max(light, vec3(0.0031308)), vec3(1.0 / 2.4)) - 0.055;
    o_color = vec4(mix(high, low, vec3(lessThanEqual(light, vec3(0.0031308)))), 1.0);
}
