// The colours of the ground, and which way it faces.
uniform vec3 paint[7];
layout(location = 0) out vec4 skin;
layout(location = 1) out vec4 bump;
void main() {
    ivec2 t = ivec2(gl_FragCoord.xy);
    vec2 u = gl_FragCoord.xy / size * 2. - 1.;
    float e = 2. / size;
    vec3 p = facing(face, u), px = facing(face, u + vec2(e, 0)), py = facing(face, u + vec2(0, e));
    vec4 here = raw(t);
    float h = high(t), sea = land.z, wet = 1. - smoothstep(sea - .006, sea + .004, h);
    float hx = max(high(t + ivec2(1, 0)), sea) - max(h, sea),
          hy = max(high(t + ivec2(0, 1)), sea) - max(h, sea);
    vec3 dx = px - p, dy = py - p, slope = dx * hx / dot(dx, dx) + dy * hy / dot(dy, dy);
    slope *= .046;
    float steep = length(slope);
    slope /= 1. + .35 * steep;
    vec3 n = normalize(p - slope);
    float up = max(h - max(sea, -.55), 0.), fine = fbm(p * 38. + seed, 5),
          mid = fbm(p * 9. + seed + 3., 5);
    vec3 c = mix(paint[2], paint[3], smoothstep(.36, .64, here.w + fine * .16 + mid * .1));
    if (marks.z > 0.) {
        float s = fbm(vec3(p.x * 2.2, p.y * 9., p.z * 2.2) + seed + mid * .7, 6);
        c = mix(c, paint[4] * 1.05, marks.z * smoothstep(-.05, .35, s) * .7);
        c *= 1. - marks.z * .35 * smoothstep(.0, .4, -s);
    }
    c = mix(c, paint[4], smoothstep(.28, .62, up + fine * .12));
    c = mix(c, paint[5], smoothstep(.62, 1.05, up + fine * .15));
    c *= 1. + fine * .42 + mid * .28;
    c *= 1. - .32 * smoothstep(.35, 1.6, steep);
    c = mix(c, c * vec3(.34, .3, .3), here.z * min(marks.y, 1.) * (paint[2].r > .4 ? .35 : .8));
    vec3 water = mix(paint[1], paint[0], smoothstep(0., .2, sea - h + mid * .03));
    float cold = abs(p.y) + mid * .16 + fine * .06 + up * .08,
          ice = marks.w > 0. ? smoothstep(1. - marks.w * .62, 1.03 - marks.w * .55, cold) : 0.;
    c = mix(vec3(dot(c, vec3(.3, .59, .11))), c, .82);
    c = mix(c, water * .6, wet);
    c = mix(c, paint[6] * (1. + fine * .12), ice);
    if (hive > 0.) {
        vec3 v = city(p);
        float b = blocks(p, 46.) * .5 + blocks(p, 120.) * .35 + blocks(p, 260.) * .15,
              s = smoothstep(.12, .5, v.x * (1. - wet) + (b - .5) * .3) * hive;
        vec3 iron = mix(vec3(.022, .021, .021), vec3(.17, .15, .13), b * b) * (1. - .45 * v.z);
        iron = mix(iron, vec3(.3, .27, .23), v.y * .7);
        c = mix(c, iron, s * .94);
        c *= 1. - .35 * v.z * (1. - wet) * hive;
        n = normalize(n + (vec3(blocks(p, 46.), blocks(p + 3., 46.), blocks(p + 7., 120.)) - .5) *
                              .34 * s);
    }
    skin = vec4(sqrt(clamp(c, 0., 1.)), wet * (1. - ice));
    bump = vec4(clamp((n - p) * .5, -.5, .5) + 128. / 255., 1.);
}
