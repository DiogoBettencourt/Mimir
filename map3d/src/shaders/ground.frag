// The shape of the ground, with a border of one texel, so that slopes also match where the sides of
// the cube meet.
out vec4 o;
float craters(vec3 p, float s) {
    p = p * s + seed;
    ivec3 c = ivec3(floor(p));
    float h = 0.;
    for (int x = -1; x < 2; x++)
        for (int y = -1; y < 2; y++)
            for (int z = -1; z < 2; z++) {
                ivec3 q = c + ivec3(x, y, z);
                vec3 r = rand3(q);
                float big = .12 + .38 * r.x * r.x * r.x,
                      d = length(p - vec3(q) - .2 - .6 * rand3(q + 77)) / big;
                if (r.y < .62 && d < 1.8)
                    h += big * (d < 1. ? (d * d - 1.) * .75 + .22 * d * d * d * d
                                       : .22 * exp(-(d - 1.) * 5.));
            }
    return h;
}

void main() {
    vec3 p = facing(face, (gl_FragCoord.xy - 1.) / size * 2. - 1.), q = p * land.x + seed;
    vec3 w = vec3(fbm(q, 4), fbm(q + 17.3, 4), fbm(q + 31.7, 4));
    float base = fbm(q + w * land.y, 9), high = smoothstep(land.z - .02, land.z + .3, base),
          h = base + land.w * (worn(q * 2.3 + w * .3 + 5., 12) - .28) * high * 1.6 +
              .05 * (worn(q * 6. + 9., 9) - .3);
    if (marks.x > 0.)
        h += marks.x * (craters(p, 2.6) * .8 + craters(p, 6.) * .75 + craters(p, 14.) * .5 +
                        craters(p, 31.) * .3);
    float crack = 0.;
    if (marks.y > 0.) {
        vec3 k = p * 2.1 + w * .55 + seed;
        float a = abs(noise(k) + .12 * fbm(k * 5., 4)),
              b = abs(noise(k * 2.3 + 9.) + .12 * fbm(k * 9., 4));
        crack = max(1. - smoothstep(0., .05, a), (1. - smoothstep(0., .045, b)) * .7) *
                smoothstep(-.25, .2, fbm(q * 1.6 + 40., 4) + .08);
        h -= crack * .07 * min(marks.y, 1.);
    }
    float v = clamp(h * .25 + .5, 0., 1.) * 65535., hi = floor(v / 256.);
    o = vec4(hi / 255., (v - hi * 256.) / 255., crack,
             clamp(fbm(q * 1.3 + w * .9 + 60., 6) * .9 + .5, 0., 1.));
}
