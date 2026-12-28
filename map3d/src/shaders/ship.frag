in vec3 l, n, m, w;
flat in float k;
uniform vec3 eye, sun, tint, bounce;
uniform float shine;
out vec4 o;
float seams(vec2 g) {
    float row = floor(g.y);
    g.x += row * .37;
    vec2 f = abs(fract(g) - .5), e = fwidth(g);
    vec2 s = smoothstep(vec2(.5) - max(e * 1.2, .035), vec2(.5), f) * (1. - smoothstep(.25, .7, e));
    return max(s.x, s.y);
}

void main() {
    vec3 N = normalize(n), V = normalize(eye - w);
    N *= dot(N, V) < 0. ? -1. : 1.;
    vec3 q = abs(m.y) > .6 ? l.xzy : abs(m.x) > .7 ? l.zyx : l;
    float day = max(dot(N, sun), 0.) * shine, grime = fbm(l * 26., 4),
          streak = noise(vec3(q.x * 150., q.y * 14., 3.)),
          seam = max(seams(q.xy * vec2(34., 46.)), .6 * seams(q.xy * vec2(90., 120.) + .3)),
          plate =
              rand3(
                  ivec3(floor(vec3(q.xy * vec2(34., 46.) + vec2(floor(q.y * 46.) * .37, 0.), 9.))))
                  .x;
    vec3 base = vec3(.135, .137, .146) * (.86 + .28 * plate);
    float gloss = .35;
    if (k > .5 && k < 1.5) {
        base = vec3(.42, .27, .10);
        gloss = .9;
    } else if (k > 1.5 && k < 2.5)
        base = mix(tint, vec3(dot(tint, vec3(.33))), .25) * .42;
    else if (k > 3.5 && k < 4.5)
        base = vec3(.035);
    base *= (1. + grime * .75 + streak * .3) * (1. - .6 * seam);
    float deep = .62 + .38 * smoothstep(-.09, .05, l.y);
    vec3 H = normalize(sun + V),
         c = base * vec3(1., .94, .85) * day * 2.1 +
             base * (vec3(.055, .06, .075) + bounce * (.24 + .3 * max(dot(N, -sun), 0.))) * deep;
    c += mix(vec3(1.), base * 4., .6) * gloss *
         (pow(max(dot(N, H), 0.), 36.) * .5 * shine +
          pow(1. - max(dot(N, V), 0.), 4.) * .05 * bounce);
    // Rows of narrow windows along the decks. Too small to see, they become a faint even glow
    // instead of a flicker.
    vec2 g = q.xy * vec2(210., 84.), f = fract(g) - .5, e = fwidth(g);
    float deck = step(.45, rand3(ivec3(int(floor(g.y)), 3, int(floor(l.x * 13.)))).x),
          lit = step(.3, rand3(ivec3(ivec2(floor(g)), 7)).y) * deck,
          see = 1. - smoothstep(.35, .9, max(e.x, e.y)),
          win = (1. - smoothstep(.12, .12 + e.x + .04, abs(f.x))) *
                (1. - smoothstep(.2, .2 + e.y + .05, abs(f.y)));
    if (k < .5 && abs(m.y) < .6 && l.x < .32)
        c += vec3(1., .62, .26) * mix(.035, lit * win * .85, see);
    if (k > 4.5)
        c = mix(vec3(1., .5, .16), vec3(1., .78, .42), .5 + .5 * sin(q.x * 400.)) * .9;
    if (k > 2.5 && k < 3.5)
        c = vec3(1., .7, .42) * 2.6;
    o = vec4(tone(c), 1.);
}
