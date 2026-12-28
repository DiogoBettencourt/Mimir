layout(location = 0) in vec2 at;
uniform vec3 middle, one, two;
uniform float css_pixel;
out float side;
out float turn;
void main() {
    float a = -at.x * 6.2831853;
    vec4 p = put(middle + one * cos(a) + two * sin(a)), q = put(middle + one * cos(a - .01) + two * sin(a - .01));
    vec2 d = normalize((q.xy / q.w - p.xy / p.w) * screen);
    p.xy += vec2(-d.y, d.x) * at.y * 1.2 * css_pixel / screen * 2. * p.w;
    gl_Position = p;
    side = at.y;
    turn = at.x;
}
