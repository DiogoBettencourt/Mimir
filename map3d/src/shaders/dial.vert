// The brass dial around the system.
layout(location = 0) in vec2 at;
uniform float rim;
out vec2 on;
void main() {
    float a = at.x * 6.2831853, r = rim + at.y * .62;
    on = at;
    gl_Position = put(vec3(cos(a) * r, 0., sin(a) * r));
}
