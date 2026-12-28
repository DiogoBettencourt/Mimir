uniform vec3 middle, one, two;
out vec2 c;
void main() {
    c = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.;
    gl_Position = put(middle + one * c.x + two * c.y);
}
