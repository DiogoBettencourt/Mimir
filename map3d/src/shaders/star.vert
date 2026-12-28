layout(location = 0) in vec4 star;
layout(location = 1) in vec3 tint;
uniform float css_pixel;
out vec3 c;
void main() {
    gl_Position = put(eye + star.xyz);
    float b = star.w;
    gl_PointSize = css_pixel * (1.7 + 3.4 * b);
    c = tint * (.34 + 1.5 * b);
}
