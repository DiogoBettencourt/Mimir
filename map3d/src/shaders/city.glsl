uniform float hive;
float blocks(vec3 p, float s) {
    vec3 q = TURN * p * s;
    return rand3(ivec3(floor(q))).x;
}

/** The hives: how far each one sprawls, its spire, and the roads that run out of it. */
vec3 city(vec3 p) {
    vec3 k = p * 3.4 + seed;
    ivec3 c = ivec3(floor(k));
    vec3 o = vec3(0);
    float rag = fbm(p * 15. + seed, 5);
    for (int x = -1; x < 2; x++)
        for (int y = -1; y < 2; y++)
            for (int z = -1; z < 2; z++) {
                ivec3 q = c + ivec3(x, y, z);
                vec3 f = (vec3(q) + .15 + .7 * rand3(q) - seed) / 3.4, r = rand3(q + 31);
                if (abs(length(f) - 1.) > .11 || r.x < .2)
                    continue;
                vec3 s = normalize(f), v = p - s;
                float d = length(v), big = .08 + .17 * r.y * r.y + .03 * r.z;
                o.x = max(o.x, 1. - smoothstep(big * .3, big, d + rag * big * .9));
                o.y = max(o.y, exp(-d * d / (big * big * .012)));
                vec3 t = normalize(cross(s, vec3(.3, .9, .2)));
                float a = atan(dot(v, t), dot(v, cross(s, t))) + rag * .5;
                o.z = max(
                    o.z, (1. - smoothstep(.0012, .0045, abs(sin(a * (2. + floor(r.z * 3.)))) * d)) *
                             (1. - smoothstep(big * .6, big * 2.2, d)));
            }
    return o;
}
