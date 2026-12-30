// A battle: both sides fire at each other, and then everything goes up at once: a flash with a
// streak like in a lens, a ball of fire, rings that run out over the disc, sparks, and more
// explosions after it.
in vec2 q;
uniform float age, tilt, force;
uniform vec2 way; // on the screen, from the winner to the loser
uniform vec3 winner, loser;
uniform sampler2D noise;
out vec4 o;

float hash(float n) { return fract(sin(n * 91.7) * 47453.5); }
float bump(float x) { return exp(-x * x); }
/// How far p is from the line between a and b.
float line(vec2 p, vec2 a, vec2 b) {
    vec2 d = b - a;
    return length(p - a - d * clamp(dot(p - a, d) / dot(d, d), 0., 1.));
}

vec3 fire() {
    vec3 light = vec3(0.);
    vec2 across = vec2(-way.y, way.x);
    for (float n = 0.; n < 9.; n++) {
        float life = (age + .8 - hash(n + 3.) * .62) / .2;
        if (life < 0. || life > 1.5) continue;
        float side = mod(n, 2.) * 2. - 1.;
        vec2 from = way * side * .3 + across * (hash(n) - .5) * .2;
        vec2 to = -way * side * (.02 + .1 * hash(n + 9.)) + across * (hash(n + 5.) - .5) * .16;
        vec3 colour = side < 0. ? winner : loser;
        if (life < 1.) {
            vec2 head = mix(from, to, life), back = mix(from, to, max(life - .4, 0.));
            float far = line(q, back, head);
            light += mix(colour, vec3(1.), .75) * bump(far / .004) + colour * bump(far / .016) * .7;
        }
        float hit = life - .9;
        if (hit > 0.) light += mix(colour, vec3(1.), .6) * bump(length(q - to) / (.012 + .05 * hit)) * (1. - hit / .6);
    }
    return light;
}

void main() {
    float r = length(q);
    if (r > (age < 0. ? .5 : 1.)) discard;
    if (age < 0.) { o = vec4(fire() * (.6 + .4 * force), 1.); return; }
    vec2 flat_ = q / vec2(1., tilt);
    float low = length(flat_), around = atan(q.y, q.x) / 6.2832 + .5;
    float run = 1. - exp(-age * 2.6), late = 1. - exp(-max(age - .18, 0.) * 1.8);
    float rough = texture(noise, flat_ * .9 + age * .02).g, fine = texture(noise, flat_ * 2.7 - age * .05).r;

    vec3 light = vec3(1., .95, .86) * (3.5 * exp(-r * r * 60.) * exp(-age * 9.) + .9 * exp(-r * 4.) * exp(-age * 5.));
    light += mix(winner, vec3(1.), .5) * exp(-abs(q.y) * 90.) * exp(-abs(q.x) * 2.2) * exp(-age * 4.) * 1.6;

    // White, then orange, then the colour of the winner.
    float size = .05 + .2 * run, inside = 1. - smoothstep(size * .55, size, r + (rough - .5) * .16 + (fine - .5) * .07);
    float heat = inside * exp(-age * 1.5) * (.45 + 1.1 * fine);
    vec3 burning = mix(winner, mix(vec3(1., .42, .1), vec3(1., .95, .8), exp(-age * 4.)), exp(-age * 1.6));
    light += burning * heat * 1.25 + winner * exp(-age * 1.3) * exp(-r * 9.) * .8;

    float torn = .45 + 1.1 * rough;
    light += mix(winner, vec3(1.), .55) * bump((low - run * .92) / (.014 + .035 * run)) * exp(-age * 1.7) * torn * 1.3;
    light += winner * smoothstep(run * .92, run * .4, low) * step(low, run * .92) * exp(-age * 3.) * .35;
    light += mix(loser, vec3(1.), .2) * bump((low - late * .62) / .03) * exp(-age * 2.) * torn;

    for (float ring = 0.; ring < 3.; ring++) {
        float turn = around * (23. + ring * 14.), ray = floor(turn), far = hash(ray + ring * 40.);
        float here = run * (.2 + .78 * far), thin = bump((fract(turn) - .5) * (3. + 9. * r));
        float along = smoothstep(here - .2 * (1. - run) - .03, here, r) * smoothstep(here + .012, here, r);
        light += mix(hash(ray + 7.) < .6 ? winner : loser, vec3(1., .9, .75), .5) * thin * along * exp(-age * (1.2 + far)) * 1.9;
    }

    // Ships that go up after the first ones. The more it matters, the more of them.
    for (float n = 0.; n < 7. * force - 1.5; n++) {
        float since = age - .2 - .19 * n - .08 * hash(n);
        if (since < 0. || since > 1.) continue;
        float turn = hash(n + 20.) * 6.2832;
        float away = length(q - vec2(cos(turn), sin(turn) * tilt) * (.1 + .24 * hash(n + 30.)));
        light += (vec3(1., .85, .6) * bump(away / (.018 + .05 * since)) * 1.6 + mix(winner, loser, step(.6, hash(n))) * bump((away - .16 * sqrt(since)) / .008)) * exp(-since * 5.);
    }
    o = vec4(light * (.5 + .5 * force) * smoothstep(1., .75, r) * smoothstep(2.6, 2., age), 1.);
}
