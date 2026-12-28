in vec3 ray;
uniform samplerCube milky;
out vec4 o;
void main() {
    vec3 c = texture(milky, ray).rgb;
    o = vec4(vec3(.0431, .0392, .0392) + c * c * .36 + grain() / 255., 1.);
}
