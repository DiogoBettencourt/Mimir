flat in vec3 colour;
flat in float size;
out vec4 o;
void main() {
    if (size < 2.5) {
        o = vec4(colour * .8, 1.);
        return;
    }
    vec2 p = gl_PointCoord * 2. - 1.;
    float r = dot(p, p);
    if (r >= 1.) discard;
    float edge = 1. - r;
    // A small white heart in a coloured glow.
    float heart = exp(-r * size * size * .16), glow = edge * edge * edge / (1. + r * size * 1.4);
    o = vec4(colour * glow * .8 + mix(colour, vec3(1.), .75) * heart * edge, 1.);
}
