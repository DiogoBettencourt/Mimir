uniform vec3 one, two;
uniform float css_pixel, wide;
out vec2 c;
void main() {
    c = vec2(gl_VertexID >> 1, (gl_VertexID & 1) * 2 - 1);
    vec4 a = put(one), b = put(two), p = c.x > .5 ? b : a;
    vec2 d = normalize((b.xy / b.w - a.xy / a.w) * screen);
    p.xy += vec2(-d.y, d.x) * c.y * wide * css_pixel / screen * 2. * p.w;
    gl_Position = p;
}
