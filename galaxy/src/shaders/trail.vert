// One ship on its way to a battle: a ribbon along an arc above the disc. The ships of a fleet fly
// `aside` of each other, and close in at the end.
uniform vec3 from, to, aside;
uniform float lift, head, tail, ratio;
uniform vec2 wide;
out vec2 q;
vec4 at(float s) {
    vec3 arc = mix(from, to, s) + vec3(0., lift * 4. * s * (1. - s), 0.);
    return seen(arc + aside * (.12 + 3. * s * (1. - s)));
}
void main() {
    float share = float(gl_VertexID >> 1) / 40.;
    q = vec2(share, float(gl_VertexID & 1) * 2. - 1.);
    float s = clamp(head - tail * (1. - share), 0., 1.);
    vec4 here = at(s), next = at(s + .01);
    if (here.w <= 0. || next.w <= 0.) { gl_Position = vec4(2., 2., 2., 1.); return; }
    vec2 way = (next.xy / next.w - here.xy / here.w) * vec2(ratio, 1.);
    way = normalize(way + 1e-6);
    vec2 across = vec2(-way.y, way.x) * q.y * wide.y * (.25 + .75 * share);
    gl_Position = vec4(here.xy / here.w + across / vec2(ratio, 1.), 0., 1.);
}
