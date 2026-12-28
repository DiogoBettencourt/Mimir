layout(location = 0) in vec3 spot;
layout(location = 1) in vec3 normal_;
layout(location = 2) in float part;
uniform vec3 middle;
uniform mat3 turn;
uniform float size;
out vec3 l, n, m, w;
flat out float k;
void main() {
    l = spot;
    m = normal_;
    n = turn * normal_;
    k = part;
    w = middle + turn * spot * size;
    vec4 p = put(w);
    p.z = p.w - .08;
    gl_Position = p;
}
