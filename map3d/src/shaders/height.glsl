// Reads the shape of the ground, as ground.frag wrote it.
uniform sampler2D ground;
vec4 raw(ivec2 t) {
    return texelFetch(ground, t + 1, 0);
}

float high(ivec2 t) {
    vec2 c = raw(t).xy;
    return ((c.x * 256. + c.y) * 255. / 65535. - .5) * 4.;
}
