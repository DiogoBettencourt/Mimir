// A square around a planet or a star.
uniform vec3 place;
uniform vec2 size;
out vec2 q;
void main() {
    q = (vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.) * 2.2;
    vec4 middle = seen(place);
    gl_Position = middle.w <= 0. ? vec4(2., 2., 2., 1.) : vec4(middle.xy / middle.w + q * size, 0., 1.);
}
