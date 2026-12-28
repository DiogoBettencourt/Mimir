in vec2 on;
uniform float fade;
out vec4 o;
float line(float x, float w) {
    return 1. - smoothstep(w * .5, w * 1.5, abs(x));
}

void main() {
    float x = on.x * 360., y = on.y, px = fwidth(x), py = fwidth(y), n = floor(x + .5), off = x - n,
          ten = mod(n, 10.) < .5 ? 1. : 0., five = mod(n, 5.) < .5 ? 1. : 0.,
          soft = clamp(.5 / px, 0., 1.);
    float a = line(y + .92, py * .8) * .55 + line(y - .92, py * .8) * .3 +
              line(off, px * .8) * step(-.92, y) *
                  step(y, ten > .5    ? .92
                          : five > .5 ? -.1
                                      : -.55) *
                  (ten > .5    ? .8
                   : five > .5 ? .6
                               : .45 * soft);
    float big = floor(on.x * 12. + .5), d = (on.x * 12. - big) * 12.2;
    a += line(abs(d) + abs(y) * .62 - .45, max(fwidth(d), py) * .8) * .9;
    a = min(a, 1.) * .42 * fade;
    o = vec4(vec3(.86, .68, .42) * a, a);
}
