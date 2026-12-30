layout(location = 0) in vec4 star;
layout(location = 1) in vec3 tint;
uniform float css_pixel;
out vec3 c;
void main() {
    gl_Position = put(eye + star.xyz);
    float b = star.w;
    c = mix(vec3(1.), pow(tint, vec3(1.6)), .8) * (.34 + 1.7 * b);
    gl_PointSize = css_pixel * (1.15 + 3.4 * b * b);
}
