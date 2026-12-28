// A square that faces the eye and covers a ball.
uniform vec3 middle;
uniform float reach;
out vec3 ray;
void main() {
    vec2 c = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.;
    vec3 d = normalize(middle - eye), r = normalize(cross(d, up)), u = cross(r, d);
    vec3 w = middle + (r * c.x + u * c.y) * reach;
    ray = w - eye;
    gl_Position = put(w);
}
