// Ships, as a photo from a spaceship nearby shows them. LIGHT leaves out what is hard to see on a
// phone.
in vec3 l, n, m, w;
flat in float k;
uniform vec3 eye, sun, star, tint, fire, bounce, below, heart, room;
uniform vec4 tile;
uniform float shine, dark;
uniform int kind;
uniform mat3 turn, onto;
uniform highp sampler3D grit;
uniform highp sampler3D solid;
uniform highp sampler2DShadow shade;
out vec4 o;

// Plates of many sizes, made by cutting a rectangle in two again and again. `cells` is how many
// whole ones fit in a length of 1. Gives which way the closest edge is, how far away, and a random
// number.
vec4 plates(vec2 p, vec2 cells, int cuts, int salt) {
    p *= cells;
    ivec2 c = ivec2(floor(p));
    vec2 f = p - vec2(c), low = vec2(0.), high = vec2(1.);
    uint h = cell(ivec3(c, salt));
    for (int i = 0; i < cuts; i++) {
        vec2 d = (high - low) / cells;
        float chance = float(h & 1023u) / 1023., at = .3 + .4 * float((h >> 10) & 1023u) / 1023.;
        if (i > 1 && chance < .22)
            break;
        int a = d.x > d.y * 1.6 ? 0 : 1;
        at = mix(low[a], high[a], at);
        if (f[a] < at) {
            high[a] = at;
            h = mixed(h + 1u);
        } else {
            low[a] = at;
            h = mixed(h + 2u);
        }
    }
    vec2 a = (f - low) / cells, b = (high - f) / cells, e = min(a, b),
         side = vec2(a.x < b.x ? -1. : 1., a.y < b.y ? -1. : 1.);
    return vec4(e.x < e.y ? vec2(side.x, 0.) : vec2(0., side.y), min(e.x, e.y),
                float(h >> 22) / 1023.);
}

// How much of the sky a place can see: few walls near it, and few further out.
float open_sky(vec3 p, vec3 N) {
    vec3 at = (p - heart) / room * .5 + .5, step_ = N / room * .5 / 64. * room.y;
    float s = 1. - .75 * textureLod(solid, at + step_ * 2.4, .6).r;
    s *= 1. - .8 * textureLod(solid, at + step_ * 6., 1.8).r;
    s *= 1. - .85 * textureLod(solid, at + step_ * 14., 3.).r;
    return s;
}

float sunlit(vec3 p, vec3 N, float slope) {
    if (dark < .5)
        return 1.;
    p = onto * (p + N * mix(.0035, .0012, slope) - heart);
    vec3 at = vec3(p.xy, -p.z) * .5 + .5;
    float s = 0., a = grain() * 6.28;
#if LIGHT
    const int LOOKS = 3;
#else
    const int LOOKS = 7;
#endif
    for (int i = 0; i < LOOKS; i++) {
        float r = sqrt((float(i) + .5) / float(LOOKS)), b = a + float(i) * 2.4;
        vec2 q = clamp(at.xy + vec2(cos(b), sin(b)) * r * vec2(.0011, .0024), .002, .998);
        s += texture(shade, vec3(tile.xy + q * tile.zw, at.z - .0008));
    }
    return s / float(LOOKS);
}

float streaks(vec3 p, float lod) {
    return textureLod(grit, vec3(p.x * 2.2, p.yz * 34.), max(lod + 4., 0.)).a - .5;
}

void main() {
    int made = int(k + .5);
    vec3 V = normalize(eye - w), N = normalize(n);
    // Seen from behind, flat parts and cloth turn around, and round ones only bend.
    float seen = dot(N, V);
    bool grown = made == 6 || made == 7, round_ = grown || made == 8;
    if (seen < 0.)
        N = round_ ? normalize(N - V * seen * 1.02) : -N;
    vec3 M = N * turn, flat_ = M, axis = abs(m);
    // The plane that the pattern lies on.
    int up_ = axis.y > .6 ? 1 : axis.x > .7 ? 0 : 2;
    vec2 q = up_ == 1 ? l.xz : up_ == 0 ? l.zy : l.xy;
    float foot = max(length(fwidth(l)), 1e-5), lod = log2(foot * 64.);
    vec4 coarse = textureLod(grit, l * 5.3 + .1, max(lod + 2.4, 0.)),
         fine = textureLod(grit, l * 31. + .4, max(lod + 5., 0.));
    // Dirt runs along the hull.
    float streak = streaks(l, lod), worn = coarse.a - .5;

    vec3 base = vec3(.2, .205, .215), glow = vec3(0.);
    float rough = .5, metal = .55, cut = 1.;
    if (kind == 1)
        base = vec3(.105, .088, .085);
    else if (kind == 2)
        base = vec3(.2, .175, .15);
    else if (kind == 5) {
        base = vec3(.036, .04, .043);
        rough = .3;
        metal = .85;
    } else if (kind == 6)
        base = vec3(.2, .2, .2);
    if (made == 1) {
        base = kind == 5 ? vec3(.36, .28, .15) : vec3(.42, .27, .11);
        rough = .32;
        metal = .95;
        cut = .4;
    } else if (made == 2) {
        base = mix(tint, vec3(dot(tint, vec3(.33))), .18) * .5;
        rough = .45;
        metal = .1;
    } else if (made == 4) {
        base *= .4;
        rough = .7;
    } else if (made == 6) {
        // Horn: dark at the root, lighter where it is thin, with fine lines along it.
        float line = textureLod(grit, vec3(l.x * 5., l.yz * 46.), max(lod + 5., 0.)).a;
        // The beast's back is dark, with the colour of its brood in patches and pale tips.
        float tip = smoothstep(.135, .2, length(l.yz + vec2(.02, 0.)));
        base = kind == 3 ? mix(mix(vec3(.05, .033, .042), tint * .22 + .02,
                                   smoothstep(.45, .7, coarse.a + (line - .5) * .4)),
                               vec3(.42, .34, .24), tip * (.35 + .65 * line))
                         : mix(vec3(.2, .16, .11), vec3(.55, .47, .34), line);
        rough = .22 + .3 * line;
        metal = 0.;
        cut = 0.;
        M = normalize(M + (fine.rgb - .5) * .35 + (coarse.rgb - .5) * .3);
    } else if (made == 7) {
        base = mix(vec3(.23, .085, .085), vec3(.36, .2, .16), coarse.a) * (.55 + .9 * fine.a);
        rough = .3;
        metal = 0.;
        cut = 0.;
        M = normalize(M + (fine.rgb - .5) * .9 + (coarse.rgb - .5) * .5);
    } else if (made == 8) {
        base = kind == 4 ? mix(vec3(.62, .57, .48), tint * .55, .16) : vec3(.56, .5, .4);
        rough = kind == 4 ? .26 : .42;
        metal = 0.;
        cut = kind == 4 ? 0. : .75;
        M = normalize(M + (coarse.rgb - .5) * .05);
    } else if (made == 9) {
        // Woven, with fine folds that run along it.
        float fold =
            textureLod(grit, vec3(l.x * 3. + l.y, l.y * 1.4, 7. * l.z), max(lod + 1., 0.)).a;
        base = mix(tint * .5, vec3(.72, .67, .6), .08 + .35 * smoothstep(.4, .9, fold)) *
               (.7 + .45 * coarse.a + .8 * streak);
        rough = .38;
        metal = 0.;
        cut = 0.;
    } else if (made == 10) {
        float rust = smoothstep(.35, .7, coarse.a + (fine.a - .5) * .6);
        base = mix(vec3(.17, .15, .135), vec3(.27, .115, .045), rust);
        rough = .55 + .3 * rust;
        metal = .5 * (1. - rust);
    }

    float sky = open_sky(l, flat_), seam = 0.;
    if (cut > 0.) {
        vec4 big = plates(q,
                          kind == 6   ? vec2(9., 14.)
                          : kind == 2 ? vec2(8., 13.)
                                      : vec2(21., 43.),
                          4, up_),
             small = plates(q + 3.7, vec2(96., 190.), 4, up_ + 5);
        float near = 1. - smoothstep(.0035, .012, foot),
              close = 1. - smoothstep(.0007, .0024, foot);
        // A gap thinner than a pixel is fainter instead.
        float gap = kind == 2 ? .00045 : .0003, edge = max(gap, foot * .75), lip = edge + .0007;
        seam = (1. - smoothstep(edge * .4, edge, big.z)) * near * min(1., gap * 1.5 / edge) *
               mix(.25, 1., fract(big.w * 23.1));
        float slim = max(.0001, foot * .75), thin = (1. - smoothstep(slim * .4, slim, small.z)) *
                                                    close * step(.35, big.w) *
                                                    min(1., .0002 / slim);
        // The edges of plates are not sharp, and no two plates lie quite the same.
        vec2 tip =
            big.xy * (1. - smoothstep(0., lip, big.z)) * .35 * near * min(1., gap * 2. / edge) +
            (fract(big.w * vec2(7.3, 31.7)) - .5) * .05 +
            (fract(small.w * vec2(11.3, 5.7)) - .5) * .1 * close + small.xy * thin * .3;
        vec3 bend = up_ == 1 ? vec3(tip.x, 0., tip.y) : up_ == 0 ? vec3(0., tip.yx) : vec3(tip, 0.);
        M = normalize(M + bend * cut + (fine.rgb - .5) * .16);
        float tone_ = (fract(big.w * 13.7) - .5) * .24 * near +
                      (fract(small.w * 17.1) - .5) * .22 * close * step(.35, big.w);
        base *= 1. + tone_ * cut;
        rough = clamp(rough + (fract(big.w * 5.1) - .5) * .18 * cut, .2, .9);
        seam = max(seam, thin * .6);
        // Paint comes off along the edges.
        float bare = smoothstep(.12, .3,
                                worn + (fine.a - .5) * .5 +
                                    .3 * (1. - smoothstep(0., lip * 1.5, big.z)) * near);
        if (made == 2 || made == 8)
            base = mix(base, vec3(.17, .165, .16), bare * (kind == 6 ? .25 : .7));
        base *= 1. - .7 * seam * cut;
    }
    if (made != 9) {
        float dirt = kind == 4 || kind == 6 ? .35 : 1.;
        base *= 1. + (worn * .7 + streak * .75) * dirt;
        base = mix(base * mix(vec3(1.), vec3(.62, .5, .4), dirt), base, smoothstep(.15, .8, sky));
    }

    N = turn * M;
    float nl = dot(N, sun), nv = max(dot(N, V), .03), day = clamp(nl, 0., 1.);
    // Light also comes through cloth and around flesh.
    float through = made == 9 ? .5 * max(-nl, 0.) : 0.;
    if (grown)
        day = clamp((nl + .15) / 1.15, 0., 1.);
    float lit = nl > -.15 || made == 9 ? shine * sunlit(l, nl < 0. ? -flat_ : flat_, abs(nl)) : 0.;
    // Round bodies already turn dark where the light only grazes them.
    if (round_)
        lit = mix(shine, lit, smoothstep(.05, .5, nl));
    vec3 light = mix(vec3(1.), star, .3) * 3.3, H = normalize(sun + V),
         gleam = mix(vec3(.045), base * 1.6, metal);
    float a = rough * rough, nh = max(dot(N, H), 0.), vh = max(dot(V, H), 0.),
          D = a * a / (3.14159 * pow(nh * nh * (a * a - 1.) + 1., 2.)),
          G = .25 / mix(nv * max(nl, .03) * 2., 1., .5 + .5 * a);
    vec3 F = gleam + (1. - gleam) * pow(1. - vh, 5.), body = base * (1. - .6 * metal);
    vec3 c = (body * (day + through) + F * min(D * G, 7.) * max(nl, 0.)) * light * lit;
    // The planet below shines on the ship, and shows in what is smooth.
    vec3 R = reflect(-V, N);
    float low = dot(N, below), spread = .25 + rough;
    vec3 rim = gleam + (1. - gleam) * pow(1. - nv, 5.) * (1. - rough) * .6;
    c += (body * smoothstep(-.6, 1., low) +
          rim * smoothstep(.35 - spread, .35 + spread, dot(R, below)) * 1.3) *
         bounce * sky;
    c += (body + rim * .5) * vec3(.010, .012, .017) * (.5 + .5 * N.y) * sky;

    // Its own engines light the stern.
    float stern = l.x + .5;
    if (kind != 3)
        c += body * fire * max(.25 - M.x, 0.) * exp(-max(stern, 0.) * 22.) * .55 * sky;

    // Rows of windows, each deck lit in places. Too small to see one by one, they become a faint
    // line.
    if ((made == 0 || made == 8 || made == 10) && kind != 5 && axis.y < .6 && kind != 4) {
        vec2 size = kind == 6   ? vec2(260., 150.)
                    : kind == 2 ? vec2(150., 95.)
                                : vec2(330., 170.),
             g = q * size, f = fract(g) - .5, e = vec2(foot) * size;
        ivec2 c2 = ivec2(floor(g));
        float deck = rand3(ivec3(c2.y, 3, up_)).x,
              part = rand3(ivec3(int(floor(g.x / 19.)), c2.y, 11)).x;
        vec3 r = rand3(ivec3(c2, 7));
        float few = kind == 2   ? .82
                    : kind == 6 ? .72
                                : .5,
              on = step(few, deck) * step(.42, part), apart = 1. - smoothstep(.3, .75, e.x),
              rows = 1. - smoothstep(.45, 1.3, e.y);
        vec2 pane = 1. - smoothstep(vec2(.17, .2) - e * .4, vec2(.22, .27) + e * .5, abs(f));
        float one = step(.38, r.x) * (.25 + 1.9 * r.y * r.y) * pane.x * pane.y,
              line = .24 * (1. - smoothstep(.1, .5 + e.y * .3, abs(f.y))),
              lamps = mix(mix(.035, line, rows) * (rows * .6 + .4), one, apart) * on;
        vec3 warm = kind == 6   ? vec3(.7, .88, 1.)
                    : kind == 1 ? vec3(1., .42, .16)
                                : mix(vec3(1., .58, .24), vec3(1., .86, .66), r.z * apart);
        glow += warm * lamps * 1.5 * smoothstep(.1, .5, sky + .25);
    }
    if (made == 5) {
        // Tall panes between dark bars.
        vec2 g = q * vec2(420., 210.), f = abs(fract(g) - .5), e = vec2(foot) * vec2(420., 210.);
        vec2 bar = smoothstep(.5 + e * .5, .36 - e * .5, f);
        float glass = mix(bar.x * bar.y, .6, smoothstep(.4, 1., e.x));
        glow += (kind == 1 || kind == 2 ? vec3(1., .3, .08)
                 : kind == 6            ? vec3(.5, .8, 1.)
                                        : mix(vec3(1., .5, .16), vec3(1., .8, .48), fine.a)) *
                glass * 1.7;
    }
    if (made == 3)
        glow +=
            kind == 3 || kind == 5 ? fire * (kind == 5 ? .9 : .8) : mix(fire, vec3(1.), .45) * 3.5;
    if (kind == 5 && made == 0) {
        // Thin lines of cold light in some of the seams.
        vec4 sign_ = plates(q + 9., vec2(6., 13.), 4, up_ + 20);
        float line = 1. - smoothstep(foot * .4, .0003 + foot, sign_.z);
        glow += fire * line * step(.86, sign_.w) * min(1., .0012 / foot) * .7;
    }
    if (made == 7)
        glow += fire * smoothstep(.62, .8, coarse.a) * .10;
    o = vec4(tone(c + glow) + grain() / 255., 1.);
}
