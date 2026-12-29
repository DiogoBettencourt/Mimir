// One triangle that covers the whole canvas.
uniform vec4 lens;
uniform vec3 ahead, side, above;
out vec3 ray;
out vec2 place;
void main() {
    vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4. - 1.;
    place = p * .5 + .5;
    vec2 q = (p - lens.zw) / lens.xy;
    ray = ahead + side * q.x + above * q.y;
    gl_Position = vec4(p, 0., 1.);
}
