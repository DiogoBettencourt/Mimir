// A flash, rings that run out over the disc, and sparks in the colours of both sides.
in vec2 q;
uniform float age, tilt, force;
uniform vec3 winner, loser;
out vec4 o;
float hash(float n) { return fract(sin(n * 91.7) * 47453.5); }
float bump(float x) { return exp(-x * x); }
void main() {
    float r = length(q), low = length(q / vec2(1., tilt));
    vec3 light = vec3(1., .93, .82) * exp(-age * 6.) * (3. * exp(-r * r * 60.) + .7 * exp(-r * 5.));
    light += winner * exp(-age * 1.5) * exp(-r * 13.) * 1.3;
    float run = 1. - exp(-age * 2.4), late = 1. - exp(-max(age - .16, 0.) * 1.9);
    light += mix(winner, vec3(1.), .45) * bump((low - run * .85) / (.012 + .03 * run)) * exp(-age * 2.1);
    light += loser * bump((low - late * .55) / .03) * exp(-age * 2.6) * .7;
    for (float ring = 0.; ring < 2.; ring++) {
        float turn = (atan(q.y, q.x) / 6.2832 + .5) * (26. + ring * 17.);
        float ray = floor(turn), far = hash(ray + ring * 40.), here = run * (.18 + .75 * far);
        float thin = bump((fract(turn) - .5) * (3. + 9. * r)), long_ = smoothstep(here - .12 * (1. - run) - .02, here, r) * smoothstep(here + .012, here, r);
        light += mix(hash(ray + 7.) < .6 ? winner : loser, vec3(1.), .4) * thin * long_ * exp(-age * (1.6 + far)) * 1.6;
    }
    o = vec4(light * force * smoothstep(1., .8, r), 1.);
}
