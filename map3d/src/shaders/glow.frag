in vec3 ray;
uniform vec3 eye, middle, tint;
uniform float reach, power;
out vec4 o;
void main() {
    vec3 d = normalize(ray), e = eye - middle;
    float b = length(e - d * dot(e, d)) / reach;
    vec3 c = tint * power * (exp(-b * 11.) * 1.1 + exp(-b * b * 190.) * 2.6) *
             (1. - smoothstep(.55, .95, b));
    o = vec4(tone(c), 0.);
}
