// What lies over the ground: clouds, lights, fires and smoke.
uniform vec2 clouds, lit;
out vec4 o;
void main() {
    ivec2 t = ivec2(gl_FragCoord.xy);
    vec3 p = facing(face, gl_FragCoord.xy / size * 2. - 1.);
    float cover = 0.;
    if (clouds.x > 0.) {
        vec3 q = p;
        for (int i = 0; i < 7; i++) {
            vec3 r = rand3(ivec3(i, int(seed * 10.), 5)) * 2. - 1.;
            r.y = (r.y < 0. ? -1. : 1.) * (.25 + .4 * abs(r.y));
            vec3 a = normalize(r);
            float d = length(q - a),
                  s = (2.3 * exp(-d * d * 42.) + .5 * exp(-d * d * 8.)) * (a.y > 0. ? 1. : -1.),
                  k = cos(s), m = sin(s);
            q = q * k + cross(a, q) * m + a * dot(a, q) * (1. - k);
        }
        vec3 s = vec3(q.x, q.y * 1.75, q.z) * 1.65 + seed * 1.7;
        vec3 w = vec3(fbm(s, 4), fbm(s + 11., 4), fbm(s + 23., 4));
        float big = fbm(s * .8 + 4., 3), n = fbm(s * 1.7 + w * .95, 9) + big * .5,
              wisps = fbm(p * 13. + w * 3. + seed, 7) +
                      .6 * fbm(vec3(q.x * 5., q.y * 10., q.z * 5.) + w * 2. + seed, 6);
        float belt = .09 * cos(p.y * 9.) - .05;
        n += belt + wisps * .24;
        float e = .5 - clouds.x;
        cover = smoothstep(e - .02, e + clouds.y, n);
        cover = pow(cover, 1.35) * .97;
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
