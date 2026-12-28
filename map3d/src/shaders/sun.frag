in vec3 ray;
uniform vec3 eye, middle;
uniform float size, end, pixel;
out vec4 o;
void main() {
    vec3 d = normalize(ray), e = (eye - middle) / size;
    float t = -dot(e, d), b = length(e + d * t), in_ = clamp((1. - b) / (t * pixel) + .5, 0., 1.),
          m = sqrt(max(1. - b * b, 0.));
    vec3 c = mix(vec3(1., .42, .14), vec3(1., .86, .62), pow(m, .6)) * in_ * 4.;
    float x = max(b - 1., 0.), off = 1. - smoothstep(.3, 1., b * size / end);
    vec3 g = vec3(1., .74, .46) * (1.1 * exp(-x * 7.) + .13 / (1. + x * x * 7.)) +
             vec3(1., .5, .26) * .036 / (1. + x * x * .5);
    c += g * off * (1. - in_);
    vec3 k = tone(c);
    o = vec4(k + grain() / 255. * k, max(in_, k.r * .6));
}
