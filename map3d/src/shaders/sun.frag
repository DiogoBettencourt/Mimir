in vec3 ray;
uniform vec3 eye, middle, star;
uniform float size, end, pixel;
out vec4 o;
// Far too bright for a camera: a white disc, light that the lens spreads, and thin rays.
void main() {
    vec3 d = normalize(ray), e = (eye - middle) / size;
    float t = -dot(e, d);
    vec3 q = e + d * t;
    float b = length(q), in_ = clamp((1. - b) / (t * pixel) + .5, 0., 1.), beyond = max(b - 1., 0.),
          off = 1. - smoothstep(.35, 1., b * size / end),
          lens = .55 * exp(-beyond * 3.4) + .1 * exp(-beyond * .85) +
                 .02 / (1. + beyond * beyond * .5);
    vec3 side = normalize(cross(d, vec3(0., 1., 0.)));
    vec2 at = vec2(dot(q, side), dot(q, cross(side, d)));
    float rays = 0.;
    for (int i = 0; i < 3; i++) {
        float a = .35 + float(i) * 1.0472;
        rays += exp(-abs(dot(at, vec2(sin(a), -cos(a)))) * (16. + b * 2.) - b * .5);
    }
    vec3 c = vec3(5. * in_) + mix(star, vec3(1.), .35) * lens * 2.4 * (1. - in_ * .5) +
             mix(star, vec3(1.), .5) * rays * .2;
    vec3 k = tone(c * mix(off * off, 1., in_));
    o = vec4(k + grain() / 255. * k, max(in_, k.r * .5));
}
