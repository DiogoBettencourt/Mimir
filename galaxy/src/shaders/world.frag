// A planet, whose ground is tinted and whose air glows in the colour of the player who holds it.
// When it is taken, the new colour runs over it from where the battle was. A star is one too.
in vec2 q;
uniform vec3 sun;               // where the light comes from: right, up and towards the eye
uniform vec3 low, high, fire;   // the ground, and what glows in the dark
uniform vec4 was, now;          // the colours of the players, and how much they show
uniform vec4 look;              // turn, seed, width of a pixel, how bright its lights are
uniform vec2 taken;             // how far the new colour is, and seconds since the battle
uniform sampler2D noise;
out vec4 o;

float bump(float x) { return exp(-x * x); }
// Turned, so that the squares of the noise never line up.
const mat3 AWAY = mat3(.36, .48, -.8, -.8, .6, 0., .48, .64, .6);
/// The noise around a point, without a direction in which it is stretched.
float cloud(vec3 p) {
    vec3 n = abs(normalize(p));
    n = n * n * n * n;
    p += look.y;
    return dot(vec3(texture(noise, p.yz).g, texture(noise, p.xz + .37).g, texture(noise, p.xy + .71).g), n / (n.x + n.y + n.z));
}

void main() {
    float r = length(q);
    if (look.w < 0.) {
        // Its disc is only the middle of the square, which leaves room for its glow.
        r *= 2.2;
        vec2 ray = abs(q) * 2.2;
        float light = 1.5 * smoothstep(1.08, .86, r) + .75 * exp(-max(r - .9, 0.) * 2.2) + .4 * exp(-ray.y * 9.) * exp(-ray.x * .8);
        o = vec4(mix(vec3(1., .55, .22), vec3(1., .95, .86), min(light * .75, 1.)) * light * smoothstep(4.8, 2.5, r), 0.);
        return;
    }
    float disc = smoothstep(1., 1. - look.z * 1.5, r);
    vec3 n = vec3(q, sqrt(max(1. - r * r, 0.)));
    // It turns around an axis that leans a little.
    float s = sin(look.x), c = cos(look.x);
    vec3 p = vec3(n.x * .94 - n.y * .34, n.x * .34 + n.y * .94, n.z);
    p = vec3(p.x * c + p.z * s, p.y, p.z * c - p.x * s);
    vec3 bent = p + (cloud(AWAY * p * .21) - .5) * vec3(1.1, -.8, .9);
    float coarse = cloud(AWAY * bent * .13), middle = cloud(bent * AWAY * .31), detail = cloud(AWAY * AWAY * bent * .74);
    float land = coarse * .5 + middle * .32 + detail * .18;
    float height = smoothstep(.4, .6, land);
    vec3 ground = mix(low, high, height) * (.45 + 1.1 * mix(middle, detail, .6));

    float day = smoothstep(-.12, .75, dot(n, sun));
    float lights = smoothstep(.6, .74, detail) * smoothstep(.4, .6, land) * look.w * (1. - .75 * day);

    // The battle is in the middle of what can be seen.
    float away = 1. - n.z + (land - .5) * .22;
    float cover = smoothstep(taken.x, taken.x - .06, away);
    vec4 held = mix(was, now, cover);
    vec3 tinted = held.rgb * (.35 + .85 * dot(ground, vec3(.4, .5, .3)) + .25 * height);
    vec3 light = mix(ground, tinted, held.a * .62) * (.05 + 1.05 * day) + fire * lights;
    light += held.rgb * held.a * (.07 + .75 * pow(1. - n.z, 2.2));
    light += mix(vec3(.35, .45, .6), vec3(0.), held.a) * pow(1. - n.z, 3.) * day * .5;
    float edge = bump((away - taken.x) / .035) * step(taken.x, 1.4) * step(0., taken.y);
    light += mix(now.rgb, vec3(1., .95, .85), .6) * edge * 1.8;
    // Where it hit, the ground still burns.
    light += vec3(1., .42, .12) * smoothstep(.42, .7, detail) * exp(-(1. - n.z) * 7.) * exp(-max(taken.y, 0.) * .8) * step(0., taken.y) * 1.6;

    light = 1.25 * light / (1. + .4 * light);

    float beyond = max(r - 1., 0.);
    vec4 around = mix(was, now, smoothstep(.9, 1.1, taken.x));
    vec3 air = around.rgb * around.a * (exp(-beyond * 9.) * .75 + exp(-beyond * 3.2) * .22) + vec3(.2, .26, .34) * (1. - around.a) * exp(-beyond * 14.) * .5;
    o = vec4(mix(air * smoothstep(1.2, .7, beyond), light, disc), disc);
}
