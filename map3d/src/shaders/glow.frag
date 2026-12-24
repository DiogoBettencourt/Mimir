// Anything that shines by itself: the sun, stars, orbit lines and the selection ring.
uniform mediump vec4 u_colour;
/// Size of the solid centre, from 0 to 1.
uniform mediump float u_core;

in mediump vec2 v_place;
in mediump float v_brightness;

out mediump vec4 o_colour;

void main() {
    mediump float distance = length(v_place);
    mediump float fade = clamp((1.0 - distance) / (1.0 - u_core), 0.0, 1.0);
    // GPUs disagree on a smoothstep whose edges are equal, so leave it out without a centre.
    mediump float core = 0.0;
    if (u_core > 0.0) {
        core = 1.0 - smoothstep(u_core * 0.92, u_core * 1.08, distance);
    }
    // The centre is solid and nearly white. Around it the light only adds to what is behind.
    mediump vec3 colour = u_colour.rgb * v_brightness;
    mediump vec3 glow = colour * fade * fade * fade * u_colour.a;
    mediump vec3 centre = mix(colour, vec3(1.0), 0.6);
    o_colour = vec4(to_srgb(mix(glow, centre, core)), core);
}
