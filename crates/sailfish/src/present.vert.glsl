#version 300 es
uniform vec4 u_linear;
uniform vec2 u_offset;
out vec2 v_uv;
void main() {
    vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)) * 2.0 - 1.0;
    v_uv = vec2(dot(u_linear.xy, corner), dot(u_linear.zw, corner)) + u_offset;
    gl_Position = vec4(corner, 0.0, 1.0);
}
