in vec2 c;
uniform vec3 tint;
uniform float power, tail;
out vec4 o;
void main() {
    float a =
        exp(-c.y * c.y * 20.) + .3 * exp(-c.y * c.y * 4.) * (1. - smoothstep(.7, 1., abs(c.y)));
    o = vec4(mix(tint, vec3(1), exp(-c.y * c.y * 34.) * .75) * a * power *
                 mix(1., tail > 0. ? pow(1. - c.x, 2.) : pow(c.x, 1.6), abs(tail)),
             0.);
}
