// A planet with its air and ring, as a photo from a spaceship shows it, seen through a square that
// faces the eye. LIGHT leaves out what is hard to see on a phone.
in vec3 ray;
uniform vec3 eye, middle, sun, air, tint, glow, star;
uniform vec2 lit;
uniform float size, pixel, thick, rings, texels, far, war, time;
uniform mat3 spin, drift;
uniform samplerCube skin, bump, veil;
uniform highp sampler3D grit;
out vec4 o;
#if LIGHT
const int STEPS = 4;
#else
const int STEPS = 6;
#endif
// How high the air reaches. It is thin, as around a real planet.
const float H = .0062;
float column(float r, float m) {
    float X = 1. / H, h = (r - 1.) / H, c = 1.2533 * sqrt(X + h);
    if (m >= 0.)
        return c / (c * m + 1.) * exp(-h);
    float x = sqrt(1. - m * m) * (X + h);
    return min(2. * sqrt(x) * exp(min(X - x, 20.)) * 1.2533 - c / (1. - c * m) * exp(-h), 1e4);
}

// Hundreds of ringlets. `w` is the width of a pixel.
float band(float r, float w) {
    float x = (r - 1.36) / .92;
    if (x < 0. || x > 1.)
        return 0.;
    float n = textureLod(grit, vec3(x * 1.3, .3, .7), log2(max(w * 90., 1.))).a * .6 +
              textureLod(grit, vec3(x * 5.1, .6, .2), log2(max(w * 350., 1.))).a * .4;
    float s = smoothstep(.22, .72, n) * smoothstep(0., .06, x) * (1. - smoothstep(.95, 1., x));
    s *= mix(.35, 1., smoothstep(.18, .3, x)) * (1. - .95 * smoothstep(.028, .02, abs(x - .7)));
    return clamp(s * 1.15, 0., .92);
}

float iron(vec3 P, float w, out float lamp) {
    float r = length(P);
    lamp = 0.;
    if (r < 1.36 || r > 1.64)
        return 0.;
    vec3 l = P * spin;
    float a = atan(l.z, l.x) / 6.2831853 + .5, dock = step(abs(fract(a * 14.) - .5), .085),
          rail = step(abs(r - 1.4), .014) + step(abs(r - 1.55), .03),
          strut = step(abs(fract(a * 168.) - .5), .13) * step(1.4, r) * step(r, 1.55);
    lamp = step(.9, fract(sin(floor(a * 504.) * 12.99 + floor(r * 70.) * 78.2) * 43758.5)) *
           (rail + dock);
    return clamp(max(rail, max(strut, dock * step(1.375, r) * step(r, 1.62))), 0., 1.);
}

void main() {
    vec3 d = normalize(ray), e = (eye - middle) / size;
    float t = -dot(e, d);
    vec3 q = e + d * t;
    float b = length(q), wide = t * pixel, inside = clamp((1. - b) / wide + .5, 0., 1.),
          top = 1. + H * 6.;
    if (b > top && rings == 0.)
        discard;
    float dusty = smoothstep(-.02, .12, air.r - air.b);
    vec3 light = mix(vec3(1.), star, .3) * 3.3,
         // Clean air scatters blue most. Dust scatters its own colour.
        S = mix(vec3(.10, .23, .56) * .5, air * .30, dusty * .85) * min(thick * 3.2, 1.05),
         // High up, ozone takes green out of low light.
        ozone = vec3(.006, .024, .002) * min(thick * 3., 1.) * (1. - dusty);
    vec3 col = vec3(0);
    float hit = t, lamp;
    if (inside > 0.) {
        hit = t - sqrt(max(1. - b * b, 0.));
        vec3 N = normalize(e + d * hit), V = -d, p = N * spin;
        float nv = max(dot(N, V), .04), day = dot(N, sun), foot = wide / sqrt(nv),
              lod = max(log2(texels * foot * .64) - .6, 0.), seen = 1. - far * .75;
        vec4 s, low = textureLod(veil, p, lod);
        vec3 pc = N * drift, base;
        float fine = 0., cl = textureLod(veil, pc, lod).r, fray = 0.;
        vec3 rough = vec3(0.);
        if (far < 1.) {
            // Detail finer than the pictures of the planet, from a small cube of noise.
            vec4 g1 = textureLod(grit, p * 6.1, max(log2(foot * 64. * 6.1), 0.)),
                 g2 = textureLod(grit, p.yzx * 21.3 + .37, max(log2(foot * 64. * 21.3), 0.)),
#if LIGHT
                 k1 = g1;
#else
                 k1 = textureLod(grit, pc * 11.3 + .2, max(log2(foot * 64. * 11.3), 0.));
#endif
            fine = ((g1.a - .5) * .5 + (g2.a - .5) * .5) * seen;
            rough = ((g1.rgb - .5) * .5 + (g2.rgb - .5)) * seen;
            fray = (k1.a - .5) * .7 * seen + (g2.a - .5) * .25 * seen;
        }
        s = textureLod(skin, normalize(p + rough * .004), lod);
        base = s.rgb * s.rgb;
        float wet = smoothstep(.3, .7, s.a + fine * .3 * (1. - abs(s.a * 2. - 1.))), dry = 1. - wet;
        cl = clamp(cl + fray * 1.5 * cl * (1.15 - cl), 0., 1.);
        float solid = 1. - exp(-cl * cl * 13. - cl * .9);
        if (day > -.2) {
            vec3 ground = base * (1. + dry * fine * 1.5);
            ground /= 1. + .55 * dot(ground, vec3(.33));
            vec3 n = normalize(spin * (p + (textureLod(bump, p, lod).xyz - 128. / 255.) * 2.1 -
                                       rough * dry * .20));
            vec3 lc = sun * drift, along = (lc - pc * day) / (max(day, 0.) + .28);
            // How much cloud is between the star and the ground, and between it and this cloud.
            float over = textureLod(veil, normalize(pc + along * .010), lod + 1.).r,
                  next = textureLod(veil, normalize(pc + along * .006), lod + .4).r,
#if LIGHT
                  after = over;
#else
                  after = textureLod(veil, normalize(pc + along * .017), lod + 1.4).r;
#endif
            vec3 through = exp(-(S * .62 + ozone) * column(1., max(day, 0.))) *
                           smoothstep(-.05, .05, day),
                 higher = exp(-(S + ozone) * .5 * column(1., max(day + .035, 0.))) *
                          smoothstep(-.075, .02, day);
            float nl = max(dot(n, sun), 0.) * smoothstep(-.03, .08, day);
            if (rings > 0.) {
                vec3 a = spin[1];
                float k = -dot(N, a) / dot(sun, a);
                if (k > 0.) {
                    vec3 P = N + sun * k;
                    float dim =
                        1. - (rings > 1.5 ? .8 * iron(P, .005, lamp) : .85 * band(length(P), .004));
                    nl *= dim;
                    higher *= dim;
                }
            }
            col = ground * nl * through * exp(-over * over * 3.6) * 1.12;
            // The star on the sea. Wind makes parts of it rougher.
            vec3 half_ = normalize(sun + V);
            float nh = max(dot(N, half_), 0.), rgh = .013 * (1. + 1.4 * fine),
                  D = rgh / (3.14159 * pow(nh * nh * (rgh - 1.) + 1., 2.)),
                  fr = .02 + .98 * pow(1. - max(dot(V, half_), 0.), 5.);
            col += wet * through * max(day, 0.) * exp(-over * over * 5.) * min(D * fr * .55, 2.6);
            // Clouds: bright tops, grey where other cloud is in the way, and never quite dark by
            // day.
            float shade = exp(-max(next - cl * .8, 0.) * 2.6 - max(after - cl * .7, 0.) * 2.2);
            float body = max(day, 0.) * (.26 + .74 * shade) * (.9 + .5 * fray) +
                         .012 * smoothstep(-.08, .02, day);
            col = mix(col, mix(tint, vec3(1.), .5 * (1. - dusty)) * higher * body * .98, solid);
            if (war > 0.)
                col = mix(col, vec3(.05, .043, .038) * through * (max(day, 0.) * .9 + .1),
                          low.a * .8 * war);
            col *= light;
        }
        if (war > 0.)
            col += mix(vec3(1., .2, .03), vec3(1., .55, .18), low.b * low.b) * low.b * war *
                   mix(3., 1., smoothstep(-.1, .3, day));
        // The night: the sky gives a little light, and cities and lava shine.
        col += (base * (1. - solid) + tint * solid * .5) * vec3(.0035, .0045, .0075);
        float li = low.g * (1. + 1.8 * fine);
        li = lit.y > 0. ? li * sqrt(max(li, 0.)) * 1.5 : li * li * li * 3.2 + li * li * .5;
        col += mix(glow, vec3(1., .84, .6), clamp(li * .5, 0., .75) * step(lit.y, 0.)) * li *
               (1. - solid * .86) *
               (lit.y > 0. ? mix(2.4, .8, smoothstep(-.1, .3, day)) * lit.y
                           : smoothstep(.04, -.1, day) * 2.6);
    }
    // The air. Most of it is close to the ground, so the steps are short there.
    if (thick > 0. && b < top) {
        float x = sqrt(top * top - b * b), from = t - x, to = mix(t + x, hit, step(.5, inside)),
              last = from;
        vec3 sum = vec3(0);
        float depth = 0.;
        for (int i = 1; i <= STEPS; i++) {
            float u = float(i) / float(STEPS);
            u = mix(u + sin(6.2831853 * u) * .1, 1. - (1. - u) * (1. - u), step(.5, inside));
            float here = mix(from, to, u), ds = here - last;
            vec3 P = e + d * (last + ds * .5);
            last = here;
            float r = max(length(P), 1.), dens = exp(-(r - 1.) / H) * ds / H;
            depth += dens * .5;
            sum += dens * exp(-S * (min(column(r, dot(P, sun) / r), 500.) * .62 + depth * .5));
            depth += dens * .5;
        }
        float mu = dot(d, sun),
              ph = .7 * .75 * (1. + mu * mu) + .3 * .5 * .5776 / pow(1.5776 - 1.52 * mu, 1.5);
        col = col * exp(-S * depth * .55 * inside) + sum * S * light * ph * .15;
    }
    float a = inside;
    vec3 c = tone(col * (1. + .2 * far));
    a = max(a, max(c.r, max(c.g, c.b)) * .7);
    if (rings > 0.) {
        vec3 A = spin[1];
        float k = -dot(e, A) / dot(d, A);
        vec3 P = e + d * k;
        float f = rings > 1.5 ? iron(P, wide * 1.5, lamp) : band(length(P), wide * 1.5);
        if (f > 0.) {
            float off = dot(P, sun),
                  dark = off < 0. ? smoothstep(.985, 1.01, length(P - sun * off)) : 1.;
            float same = step(0., dot(A, sun) * dot(A, -d));
            vec3 r = rings > 1.5
                         ? tone(vec3(.16, .13, .1) * light * (dark * .9 + .04) +
                                vec3(1., .6, .25) * lamp * .8)
                         : tone(mix(vec3(.70, .64, .56), vec3(.72, .74, .76),
                                    smoothstep(1.4, 2.1, length(P))) *
                                light * mix(.12, .24, same) * (dark * .99 + .005) * (.5 + .6 * f));
            if (k < hit || inside < .5) {
                float w = k < hit ? f : f * (1. - inside);
                c = mix(c, r, w);
                a = mix(a, 1., w);
            }
        }
    }
    o = vec4(c + grain() / 255. * a, a);
}
