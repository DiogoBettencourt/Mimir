in vec3 ray;
uniform samplerCube milky;
out vec4 o;
void main() {
    vec3 c = texture(milky, ray).rgb;
    vec3 l = c * c * .20;
    o = vec4(pow(l, vec3(1. / 2.2)) + grain() / 255., 1.);
}
