// Random numbers and noise that are the same on every device, and the sides of a cube map.
uint mixed(uint h) {
    h ^= h >> 16;
    h *= 0x7feb352du;
    h ^= h >> 15;
    h *= 0x846ca68bu;
    h ^= h >> 16;
    return h;
}

uint cell(ivec3 p) {
    return mixed(uint(p.x) * 0x8da6b343u ^ uint(p.y) * 0xd8163841u ^ uint(p.z) * 0xcb1ab31fu);
}

float grad(ivec3 c, vec3 f) {
    uint h = cell(c);
    vec3 g = vec3(h & 1023u, (h >> 10) & 1023u, (h >> 20) & 1023u) / 511.5 - 1.;
    return dot(g, f);
}

vec3 rand3(ivec3 c) {
    uint h = cell(c);
    return vec3(h & 1023u, (h >> 10) & 1023u, (h >> 20) & 1023u) / 1023.;
}

float noise(vec3 p) {
    ivec3 i = ivec3(floor(p));
    vec3 f = fract(p), u = f * f * f * (f * (f * 6. - 15.) + 10.);
    ivec2 e = ivec2(0, 1);
    return mix(
        mix(mix(grad(i, f), grad(i + e.yxx, f - vec3(1, 0, 0)), u.x),
            mix(grad(i + e.xyx, f - vec3(0, 1, 0)), grad(i + e.yyx, f - vec3(1, 1, 0)), u.x), u.y),
        mix(mix(grad(i + e.xxy, f - vec3(0, 0, 1)), grad(i + e.yxy, f - vec3(1, 0, 1)), u.x),
            mix(grad(i + e.xyy, f - vec3(0, 1, 1)), grad(i + e.yyy, f - vec3(1)), u.x), u.y),
        u.z);
}

const mat3 TURN = mat3(0., .8, .6, -.8, .36, -.48, -.6, -.48, .64);
float fbm(vec3 p, int n) {
    float s = 0., a = .6;
    for (int i = 0; i < n; i++) {
        s += a * noise(p);
        p = TURN * p * 2.03;
        a *= .5;
    }
    return s;
}

float ridges(vec3 p, int n) {
    float s = 0., a = .5, w = 1.;
    for (int i = 0; i < n; i++) {
        float r = 1. - abs(noise(p) * 1.5);
        r *= r;
        s += r * a * w;
        w = clamp(r * 1.6, 0., 1.);
        p = TURN * p * 2.1;
        a *= .5;
    }
    return s;
}

vec3 facing(int f, vec2 u) {
    return normalize(f == 0   ? vec3(1, -u.y, -u.x)
                     : f == 1 ? vec3(-1, -u.y, u.x)
                     : f == 2 ? vec3(u.x, 1, u.y)
                     : f == 3 ? vec3(u.x, -1, -u.y)
                     : f == 4 ? vec3(u.x, -u.y, 1)
                              : vec3(-u.x, -u.y, -1));
}
