// A strike on the ground: a white flash, a ring of blast that runs outwards, and embers that cool.
in vec2 c;
uniform float age, seed;
out vec4 o;
void main() {
    float d = length(c), n = noise(vec3(c * 4., seed)), k = noise(vec3(c * 13., seed + 4.)),
          x = d + n * .34 + k * .1;
    if (d > 1.) {
        o = vec4(0);
        return;
    }
    float front = 1. - exp(-age * 2.6),
          ring = exp(-pow((x - front * .82) * 13., 2.)) * exp(-age * 2.3),
          flash = exp(-x * x * 26.) * exp(-age * 3.2) * 2.4,
          ember = smoothstep(.5, .0, x) * smoothstep(-.25, .45, k + .2 - x * .5) * exp(-age * .75) *
                  min(age * 5., 1.);
    vec3 h = vec3(1., .62, .3) * ring * .42 + vec3(1., .86, .66) * flash +
             mix(vec3(.9, .13, .02), vec3(1., .5, .14), exp(-age * 1.4)) * ember * 1.1;
    o = vec4(min(h, 1.), 0.) * (1. - smoothstep(.85, 1., d));
}
