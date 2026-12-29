// Draws blocks of 64 stars. Each star is eight bytes in a texture, and comes with no other data.
layout(location = 0) in vec4 corner; // of its cube, from the eye, and the width of the cube
layout(location = 1) in vec2 block;  // its number, and the level of the cube
uniform highp usampler2D stars;
uniform sampler2D palette;
uniform vec4 lens;
uniform vec3 ahead, side, above;
uniform float reach, ratio, largest, gain;
flat out vec3 colour;
flat out float size;
void main() {
    int first = int(block.x) * 64 + gl_VertexID;
    uvec2 star = texelFetch(stars, ivec2(first & 1023, first >> 10), 0).rg;
    uint light = star.g >> 16 & 255u;
    vec3 share = vec3(star.r & 65535u, star.r >> 16, star.g & 65535u);
    vec3 p = corner.xyz + (share + .5) / 65536. * corner.w;
    float depth = dot(p, ahead), near = corner.w * reach;
    // The same as in sight.rs: 1 at the edge of what can be seen.
    float strength = near * near / max(dot(p, p), 1e-12) * (.25 + .75 * float(light) / 255.);
    if (light == 0u || strength <= 1. || depth <= 0.) {
        gl_Position = vec4(2., 2., 2., 1.);
        gl_PointSize = 1.;
        return;
    }
    float bright = log2(strength);
    // Faint stars differ in light, and bright ones also in size.
    float wide = 1.1 + .2 * bright + .06 * bright * bright + .0016 * bright * bright * bright * bright;
    size = min(max(wide * ratio, 1.), largest);
    float power = min(bright * .055 + bright * bright * .022, 1.2);
    colour = texelFetch(palette, ivec2(star.g >> 24, int(block.y)), 0).rgb * power * gain;
    gl_PointSize = size;
    gl_Position = vec4((vec2(dot(p, side), dot(p, above)) * lens.xy + lens.zw * depth) / depth, 0., 1.);
}
