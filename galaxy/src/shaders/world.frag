// A planet as the 3D map of its system shows it, in one step and from less far away: ground with
// hills, seas, weather and air. The player who holds it tints the ground and the air. When it is
// taken, the new colour runs over it from where the battle was. A star is one too.
in vec2 q;
uniform vec3 sun;             // where the light comes from: right, up and towards the eye
uniform vec3 paint[7];        // see `Look` in map3d, as for the next ones
uniform vec4 land, marks;
uniform vec3 air, tint, glow; // of a star, `glow` is its light
uniform vec4 sky;             // how much cloud, how soft it is, how thick the air is, and the ring
uniform vec3 lit;             // cities, lava, and how much is built over
uniform vec4 was, now;        // the colours of the players, and how much they show
uniform vec4 look;            // turn, seed, width of a pixel, and how far the axis leans
uniform vec2 taken;           // how far the new colour is, and seconds since the battle
uniform sampler2D noise;
out vec4 o;

float bump(float x) { return exp(-x * x); }
vec3 tone(vec3 c) {
    c = c * (2.51 * c + .03) / (c * (2.43 * c + .59) + .14);
    return pow(clamp(c, 0., 1.), vec3(1. / 2.2));
}
// Turned, so that the squares of the noise never line up.
const mat3 AWAY = mat3(.36, .48, -.8, -.8, .6, 0., .48, .64, .6);
/// The noise around a point, without a direction in which it is stretched.
float cloud(vec3 p) {
    vec3 n = abs(normalize(p));
    n = n * n * n * n;
    p += look.y;
    return dot(vec3(texture(noise, p.yz).g, texture(noise, p.xz + .37).g, texture(noise, p.xy + .71).g), n / (n.x + n.y + n.z));
}

/// How high the ground is, how rough, and where it is cracked.
vec3 high(vec3 p) {
    vec3 bent = p + (cloud(AWAY * p * .21) - .5) * vec3(1.1, -.8, .9) * land.y;
    float middle = cloud(bent * AWAY * .33 * land.x), fine = cloud(AWAY * AWAY * bent * .9);
    float h = (cloud(AWAY * bent * .12 * land.x) - .5) * 3.4 + (middle - .5) * 1.5 + (fine - .5) * 1.1;
    // One crater in some of the cells of a grid, in two sizes.
    for (float s = 3.; marks.x > 0. && s < 9.; s += 4.) {
        vec3 g = p * s + look.y, c = floor(g);
        float r = fract(sin(dot(c, vec3(12.99, 78.23, 37.72))) * 43758.5), d = length(g - c - .5) / (.2 + .28 * r);
        h += marks.x * step(.35, r) * (smoothstep(.95, .3, d) * -.45 + .3 * bump((d - .95) / .14)) * smoothstep(1.3, 1., d) * 2. / s;
    }
    return vec3(h, fine, abs(middle - .5) + abs(fine - .5) * .3);
}

void main() {
    float r = length(q);
    if (look.w < 0.) {
        // Its disc is only the middle of the square, which leaves room for its glow.
        r *= 2.2;
        float beyond = max(r - .9, 0.), rays = 0.;
        for (float a = .35; a < 3.; a += 1.0472) rays += exp(-abs(dot(q, vec2(sin(a), -cos(a)))) * 44. - r * .9);
        vec3 light = vec3(5. * smoothstep(1.03, .95, r)) + mix(glow, vec3(1.), .3) * (1.3 * exp(-beyond * 3.) + .22 * exp(-beyond * .9)) + mix(glow, vec3(1.), .5) * rays * .5;
        o = vec4(tone(light * smoothstep(4.8, 2., r)), 0.);
        return;
    }
    // It turns around an axis that leans.
    float s = sin(look.x), c = cos(look.x), a = sin(look.w), b = cos(look.w);
    mat3 turn = mat3(c, 0., -s, 0., 1., 0., s, 0., c) * mat3(b, a, 0., -a, b, 0., 0., 0., 1.) * mat3(1., 0., 0., 0., .92, -.39, 0., .39, .92);
    float disc = smoothstep(1., 1. - look.z * 1.5, r), beyond = max(r - 1., 0.);
    vec3 n = r < 1. ? vec3(q, sqrt(1. - r * r)) : vec3(q / r, 0.);
    vec3 p = turn * n, to = turn * sun;
    float day = dot(n, sun), rim = 1. - n.z;
    float dusty = smoothstep(-.02, .12, air.r - air.b), thick = min(sky.z * 1.1, 1.);

    vec3 ground = high(p), on = normalize(to - p * day + 1e-4) * .022;
    float h = ground.x, up = h - max(land.z, -.7);
    float wet = smoothstep(.03, -.03, h - land.z);
    vec3 base = mix(paint[2], paint[3], smoothstep(.42, .58, ground.y));
    base = mix(base, paint[4], smoothstep(.15, .6, up + (ground.y - .5) * .6));
    base = mix(base, paint[5], smoothstep(.6, 1.1, up));
    base = mix(base, paint[3], marks.z * smoothstep(.45, .6, cloud(vec3(p.x, p.y * 5., p.z) * .2)) * .7);
    base *= .55 + .9 * ground.y;
    float crack = marks.y * smoothstep(.045, .01, ground.z) * smoothstep(-.4, .4, up);
    base *= 1. - .5 * min(crack, 1.);
    float town = lit.z * smoothstep(.5, .68, ground.y) * (1. - wet);
    base = mix(base, vec3(.2, .19, .18), town * .35);
    base = mix(base, mix(paint[1], paint[0], smoothstep(0., .35, land.z - h)), wet);
    base = mix(base, paint[6], smoothstep(1. - marks.w * .3, 1.04 - marks.w * .3, abs(p.y) + (ground.y - .5) * .25) * step(.01, marks.w));

    // Hills are bright towards the star, and dark behind.
    float slope = (high(normalize(p + on)).x - h) * (1. - wet) * (.6 + land.w);
    float hills = clamp(1. - slope * 1.7 * sqrt(max(1. - day * day, 0.05)), .25, 1.8);

    // Weather drifts over it, wound up by a slower wind.
    vec3 w = p + (cloud(p * .3 + 3.) - .5) * vec3(1.5, -.4, -1.3) + look.x * .02;
    w += (cloud(AWAY * w * .5) - .5) * vec3(-.4, .3, .5);
    float veil = cloud(w * vec3(.24, .42, .24)) * .62 + cloud(AWAY * w * .8) * .38, open_ = .62 - .28 * sky.x;
    float solid = sky.x > 0. ? smoothstep(open_, open_ + .05 + .16 * sky.y, veil) * .95 : 0.;

    // The battle is in the middle of what can be seen.
    float away = rim + (ground.y - .5) * .3;
    float cover = smoothstep(taken.x, taken.x - .06, away);
    vec4 held = mix(was, now, cover);
    vec3 flag = held.rgb * held.rgb;
    base = mix(base, flag * (.25 + 1.6 * dot(base, vec3(.3, .5, .2))), held.a * .42);

    // Clean air scatters blue most, and dust its own colour. Low light is red.
    vec3 S = mix(vec3(.10, .23, .56), air, dusty * .85) * thick;
    float high_ = smoothstep(-.1, .35, day);
    vec3 through = high_ * exp(-S * 1.1 * exp(-max(day, 0.) * 7.) * 2.);
    vec3 cloudy = mix(tint, flag + .25, held.a * .25);
    vec3 light = mix(base * hills * max(day, 0.) * (1. - .5 * solid), cloudy * (.05 + .8 * max(day, 0.)), solid) * through * 2.2;
    vec3 half_ = normalize(sun + vec3(0., 0., 1.));
    light += wet * (1. - solid) * pow(max(dot(n, half_), 0.), 60.) * .5 * through;

    float night = 1. - smoothstep(-.1, .25, day);
    light += glow * (lit.x * town * smoothstep(.52, .8, ground.y) * night * 3. + lit.y * min(crack, 1.) * mix(.7, 1.6, night)) * (1. - solid * .8);
    light += base * .02;

    // The air is a thin line of light around the day.
    vec3 breath = mix(S * 1.6, flag * 1.5 + .03, held.a * .85);
    light = light * (1. - thick * .35 * pow(rim, 3.)) + breath * pow(rim, 2.6) * (.12 * held.a + max(day + .15, 0.) * 1.2);
    light += flag * held.a * .012;

    float edge = bump((away - taken.x) / .035) * step(taken.x, 1.4) * step(0., taken.y);
    light += mix(now.rgb, vec3(1., .95, .85), .6) * edge * 3.;
    // Where it hit, the ground still burns.
    light += vec3(1., .3, .06) * smoothstep(.42, .7, ground.y) * exp(-rim * 7.) * exp(-max(taken.y, 0.) * .8) * step(0., taken.y) * 2.5;

    vec4 around = mix(was, now, smoothstep(.9, 1.1, taken.x));
    vec3 halo = S * (1. - around.a) * exp(-beyond * 45.) * thick * smoothstep(-.3, .5, day) * 1.4;
    halo += around.rgb * around.rgb * around.a * (exp(-beyond * 16.) * .6 + exp(-beyond * 3.2) * .13);
    o = vec4(mix(tone(halo * smoothstep(1.2, .7, beyond)), tone(light), disc), disc);

    if (sky.w > 0.) {
        vec3 axis = vec3(a, b * .92, b * .39);
        float z = -dot(q, axis.xy) / axis.z, far = length(vec3(q, z)), x = (far - 1.36) / .76;
        float ring = sky.w < 1.5 ? smoothstep(.3, .62, texture(noise, vec2(x * .8, .3)).g) * .85 : max(step(abs(x - .1), .04), step(abs(x - .34), .08)) * .9;
        ring *= step(0., x) * step(x, 1.) * (z > 0. ? 1. : 1. - disc);
        // The planet throws its shadow on it.
        vec3 at = vec3(q, z);
        float along = dot(at, sun), dark = along < 0. ? smoothstep(.95, 1.05, length(at - sun * along)) : 1.;
        vec3 ice = tone((sky.w < 1.5 ? vec3(.7, .68, .62) : vec3(.3, .24, .18)) * (.04 + .8 * dark));
        o = mix(o, vec4(ice, 1.), ring);
    }
}
