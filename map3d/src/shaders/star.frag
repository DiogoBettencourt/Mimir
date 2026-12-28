in vec3 c;
out vec4 o;
void main() {
    vec2 p = gl_PointCoord * 2. - 1.;
    float d = dot(p, p);
    o = vec4(c * exp(-d * 4.) * (1. - smoothstep(.7, 1., d)), 0.);
}
