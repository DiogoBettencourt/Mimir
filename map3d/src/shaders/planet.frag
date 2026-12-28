// A planet with its air and ring, seen through a square that faces the eye.
in vec3 ray;
uniform vec3 eye, middle, sun, air, tint, glow;
uniform vec2 lit;
uniform float size, pixel, thick, rings, texels, far, war, time;
uniform mat3 spin, drift;
uniform samplerCube skin, bump, veil;
out vec4 o;
const float H = .0135;
float column(float r, float m) {
    float X = 1. / H, h = (r - 1.) / H, c = sqrt(X + h);
    if (m >= 0.)
        return c / (c * m + 1.) * exp(-h);
    float x = sqrt(1. - m * m) * (X + h);
    return min(2. * sqrt(x) * exp(min(X - x, 20.)) * 1.2533 - c / (1. - c * m) * exp(-h), 1e4);
}

float band(float r, float w) {
    float x = (r - 1.42) / .83;
    if (x < 0. || x > 1.)
        return 0.;
    float s = .62 + .24 * (1. - smoothstep(.02, .06, w)) * sin(x * 47.) * sin(x * 19. + 1.) +
              .18 * sin(x * 131.) * (1. - smoothstep(.006, .02, w));
    s *= smoothstep(0., .1, x) * (1. - smoothstep(.93, 1., x));
    s *= 1. - .92 * smoothstep(.02, .0, abs(x - .66) - .018);
    return clamp(s, 0., 1.) * .8;
}

// The iron ring: two rails, struts between them, and docks with lit windows. Gives its colour, and
// how solid it is.
vec4 iron(vec3 P, float w, vec3 light) {
    float r = length(P);
    if (r < 1.36 || r > 1.64)
        return vec4(0);
    vec3 l = P * spin;
    float a = atan(l.z, l.x) / 6.2831853 + .5, dock = step(abs(fract(a * 14.) - .5), .085),
          rail = step(abs(r - 1.4), .014) + step(abs(r - 1.55), .03),
          strut = step(abs(fract(a * 168.) - .5), .13) * step(1.4, r) * step(r, 1.55),
          fine = 1. - smoothstep(.006, .02, w);
    float solid = clamp(
              max(rail, max(strut * mix(.5, 1., fine), dock * step(1.375, r) * step(r, 1.62))), 0.,
              1.),
          plate = fract(sin(floor(a * 504.) * 12.99 + floor(r * 70.) * 78.2) * 43758.5);
    vec3 c = mix(vec3(.05, .048, .046), vec3(.2, .16, .12), mix(.5, plate, fine)) * light;
    c += vec3(1., .55, .2) * mix(.09, step(.9, plate) * .38, fine) * (rail + dock);
    return vec4(c, solid);
}

void main() {
    vec3 d = normalize(ray), e = (eye - middle) / size;
    float t = -dot(e, d);
    vec3 q = e + d * t;
    float b = length(q), wide = t * pixel, inside = clamp((1. - b) / wide + .5, 0., 1.);
    vec3 star = vec3(1., .93, .84) * 1.8, S = air * thick;
    vec3 col = vec3(0);
    float hit = t;
    if (inside > 0.) {
        hit = t - sqrt(max(1. - b * b, 0.));
        vec3 N = normalize(e + d * hit), V = -d, p = N * spin, l = sun * spin;
        float nv = max(dot(N, V), .04), day = dot(N, sun),
              lod = max(log2(texels * wide * .64 / sqrt(nv)), 0.);
        vec4 s = textureLod(skin, p, lod);
        vec3 base = s.rgb * s.rgb,
             n = normalize(spin * (p + (textureLod(bump, p, lod).xyz - 128. / 255.) * 2.));
        vec3 pc = N * drift, lc = sun * drift;
        float cl = textureLod(veil, pc, lod).r, to = textureLod(veil, pc + lc * .014, lod + .5).r,
              shade =
                  textureLod(veil, pc + (lc - pc * day) * .02 / (max(day, 0.) + .25), lod + 1.).r;
        vec4 low = textureLod(veil, p, lod);
        float li = low.g;
        vec3 through = exp(-S * column(1., day) * .55) * smoothstep(-.09, .06, day);
        float nl = max(dot(n, sun), 0.) * smoothstep(-.05, .12, day);
        if (rings > 0.) {
            vec3 a = spin[1];
            float k = -dot(N, a) / dot(sun, a);
            if (k > 0.)
                nl *= 1. - (rings > 1.5 ? .8 * iron(N + sun * k, .005, vec3(0)).a
                                        : .75 * band(length(N + sun * k), .005));
        }
        col = base * nl * through * (1. - .62 * shade);
        vec3 half_ = normalize(sun + V);
        float nh = max(dot(n, half_), 0.), fr = .02 + .98 * pow(1. - max(dot(V, half_), 0.), 5.);
        col += s.a * through * nl * (1. - shade * .8) * (pow(nh, 420.) * .2 + pow(nh, 40.) * .045) *
               (1. + 4. * fr);
        col = mix(col,
                  tint * through * (max(day, 0.) * .8 + .03) *
                      (1. - .42 * clamp((to - cl * .55) * 1.5, 0., 1.)),
                  cl * .94);
        if (war > 0.)
            col = mix(col, vec3(.035, .03, .027) * through * (max(day, 0.) * .9 + .1),
                      low.a * .72 * war);
        col *= star;
        if (war > 0.)
            col += mix(vec3(1., .2, .03), vec3(1., .55, .18), low.b * low.b) * low.b * war *
                   (.75 + .25 * sin(time * 5. + p.x * 70. + sin(time * 3.1 + p.y * 90.) * 2.)) *
                   mix(2.6, 1.1, smoothstep(-.1, .3, day));
        col += (base * (1. - cl) + tint * cl * .7) * vec3(.0045, .0055, .008);
        col += glow * (lit.y > 0. ? li * sqrt(li) : li) * (1. - cl * .8) *
               (lit.y > 0. ? mix(1.5, .75, smoothstep(-.1, .3, day)) * lit.y
                           : smoothstep(.06, -.14, day) * 2.2);
    }
    // The air: light scattered towards the eye along the ray, reddened where the star is low.
    float top = 1. + H * 7.;
    if (thick > 0. && b < top) {
        float x = sqrt(top * top - b * b), from = t - x, to = mix(t + x, hit, step(.5, inside)),
              ds = (to - from) / 14.;
        vec3 sum = vec3(0);
        float depth = 0.;
        for (int i = 0; i < 14; i++) {
            vec3 P = e + d * (from + ds * (float(i) + .5));
            float r = length(P), dens = exp(-(max(r, 1.) - 1.) / H) * ds / H;
            depth += dens * .5;
            sum += dens *
                   exp(-S * (min(column(max(r, 1.), dot(P, sun) / r), 500.) * .55 + depth * .55));
            depth += dens * .5;
        }
        float mu = dot(d, sun), ph = .62 * (1. + mu * mu) * .75 +
                                     .38 * .5 * (1. - .5776) / pow(1.5776 - 1.52 * mu, 1.5);
        col = col * exp(-S * depth * .35 * inside) + sum * S * star * ph * .1;
    }
    float a = inside;
    col = mix(vec3(dot(col, vec3(.25, .6, .15))), col, .88 + .3 * far) * (1. + .3 * far);
    vec3 c = tone(col);
    a = max(a, max(c.r, max(c.g, c.b)) * .5);
    if (rings > 0.) {
        vec3 A = spin[1];
        float k = -dot(e, A) / dot(d, A);
        vec3 P = e + d * k;
        vec4 m = rings > 1.5 ? iron(P, wide * 1.5, vec3(1)) : vec4(0);
        float f = rings > 1.5 ? m.a : band(length(P), wide * 1.5);
        if (f > 0.) {
            float off = dot(P, sun),
                  dark = off < 0. ? smoothstep(.97, 1.03, length(P - sun * off)) : 1.;
            vec3 r = tone(vec3(.62, .68, .76) * star * .24 * (dark * .97 + .03));
            if (rings > 1.5)
                r = tone(iron(P, wide * 1.5,
                              star * 1.3 * (dark * .96 + .04) * (.35 + .65 * abs(dot(A, sun))))
                             .rgb);
            if (k < hit || inside < .5) {
                float w = k < hit ? f : f * (1. - inside);
                c = mix(c, r, w);
                a = mix(a, 1., w);
            }
        }
    }
    c += grain() / 255. * a;
    o = vec4(c, a);
}
