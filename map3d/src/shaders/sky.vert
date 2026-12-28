out vec3 ray;
void main() {
    vec2 c = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.);
    gl_Position = vec4(c, 0, 1);
    ray = ahead + right * (c.x - lens.z) / lens.x + up * (c.y - lens.w) / lens.y;
}
