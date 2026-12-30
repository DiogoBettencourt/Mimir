// What lies over the ground: clouds, lights, fires and smoke.
uniform vec2 clouds, lit;
out vec4 o;
void main() {
    ivec2 t = ivec2(gl_FragCoord.xy);
    vec3 p = facing(face, gl_FragCoord.xy / size * 2. - 1.);
    float cover = 0.;
    if (clouds.x > 0.) {
        // Weather: air that turns around itself at every size, storms, and calm dry belts.
        vec3 q = p;
        for (int i = 0; i < 9; i++) {
            vec3 r = rand3(ivec3(i, int(seed * 10.), 5)) * 2. - 1.;
            r.y = (r.y < 0. ? -1. : 1.) * (.3 + .42 * abs(r.y));
            vec3 a = normalize(r);
            float d = length(q - a), z = .5 + rand3(ivec3(i, 9, int(seed))).x,
                  s = (3.4 * exp(-d * d * 110. / z) + 1.1 * exp(-d * d * 22. / z)) *
                      (a.y > 0. ? 1. : -1.),
                  k = cos(s), m = sin(s);
            q = q * k + cross(a, q) * m + a * dot(a, q) * (1. - k);
        }
        float f = 2.1;
        for (int i = 0; i < 7; i++) {
            vec3 g = noised(q * f + seed * 1.3 + float(i)).yzw;
            q = normalize(q + cross(q, g) * .105 / f * (1. + .5 * float(i & 1)));
            f *= 1.55;
        }
        float lat = abs(p.y), belt = .15 * exp(-p.y * p.y * 90.) +
                                     .17 * exp(-pow(lat - .66, 2.) * 16.) -
                                     .15 * exp(-pow(lat - .32, 2.) * 34.);
        vec3 s = vec3(q.x, q.y * 1.7, q.z) * 2.1 + seed * 1.7;
        float big = fbm(s, 10), small = fbm(s * 5.3 + 11., 7),
              fibre = fbm(vec3(q.x * 3., q.y * 19., q.z * 3.) + seed, 7);
        float e = .43 - clouds.x * .78, n = big + belt + small * .36;
        float deep = smoothstep(e, e + .46, n);
        float thin = smoothstep(e - .16, e + .25, big + belt + fibre * .5) * .2 *
                     smoothstep(-.1, .35, fibre + .1);
        // Fields of small clouds over the sea and warm land.
        vec3 puff = p * 104. + small * 3.;
        ivec3 c = ivec3(floor(puff));
        float gap = 9.;
        for (int x = -1; x < 2; x++)
            for (int y = -1; y < 2; y++)
                for (int z = -1; z < 2; z++) {
                    ivec3 other = c + ivec3(x, y, z);
                    gap = min(gap, length(puff - vec3(other) - rand3(other)));
                }
        float field =
            smoothstep(.02, .3, fbm(q * 2.7 + seed + 90., 5) + clouds.x * .3 - .1) * (1. - lat);
        float puffs =
            smoothstep(.5, .12, gap + small * .5) * field * .30 * smoothstep(-.25, .3, small);
        cover = clamp(deep + (thin + puffs) * (1. - deep), 0., 1.) * smoothstep(0., .1, clouds.x);
    }
    float glow = 0.;
    if (lit.y > 0.) {
        vec4 g = raw(t);
        glow = g.z * lit.y * smoothstep(.3, .75, fbm(p * 6. + seed, 5) + .6) * .8 +
               lit.y * .5 * smoothstep(.36, .52, fbm(p * 3.4 + seed + 8., 6)) *
                   smoothstep(.1, .35, fbm(p * 40., 4) + .12);
    }
    if (lit.x > 0.) {
        float h = high(t), dry = smoothstep(land.z, land.z + .03, h) *
                                 (1. - smoothstep(.45, .75, h - max(land.z, -.3))) *
                                 (1. - smoothstep(.72, .86, abs(p.y)));
        float crowd = smoothstep(.02, .42, fbm(p * 3.1 + seed + 20., 5)),
              near = land.z > -1. ? 1. - smoothstep(.02, .24, h - land.z) : .55;
        vec3 k = p * 27. + fbm(p * 9., 3) * 1.3;
        float a = 1e3, b = 1e3;
        ivec3 c = ivec3(floor(k));
        for (int x = -1; x < 2; x++)
            for (int y = -1; y < 2; y++)
                for (int z = -1; z < 2; z++) {
                    ivec3 q = c + ivec3(x, y, z);
                    float d = length(k - vec3(q) - rand3(q));
                    if (d < a) {
                        b = a;
                        a = d;
                    } else
                        b = min(b, d);
                }
        float roads = (1. - smoothstep(.0, .055, b - a)) * .4,
              towns = pow(1. - smoothstep(0., .42, a), 2.5) * 1.3,
              spark = smoothstep(.02, .4, noise(p * 230.) + noise(p * 110.) * .6);
        glow += lit.x * dry *
                (crowd * (.35 + near) *
                     (towns * (.45 + spark) + roads * (.3 + spark) + spark * .3 * crowd) +
                 .14 * towns * spark);
        if (hive > 0.) {
            vec3 v = city(p);
            float wet = 1. - smoothstep(land.z - .006, land.z + .004, h), b = blocks(p, 120.),
                  s = v.x * (1. - wet);
            glow += lit.x * hive * (1. - wet) *
                    (s * (.07 + .75 * smoothstep(.8, .97, b) * (.3 + spark) +
                          .5 * smoothstep(.86, .98, blocks(p, 260.))) +
                     v.y * 1.2 + v.z * .34 * (.35 + spark));
        }
    }
    // Where the war is: fires in a few regions, and the smoke above them.
    float zone = smoothstep(.0, .26, fbm(p * 2.7 + seed + 70., 4)),
          burn = smoothstep(.2, .46, fbm(p * 21. + seed, 6) + .25 * noise(p * 120.)) * zone,
          smoke = zone *
                  smoothstep(-.12, .34, fbm(p * vec3(6., 9., 6.) + fbm(p * 5., 4) * 2. + seed, 6));
    o = vec4(cover, clamp(glow, 0., 1.), burn, smoke);
}
