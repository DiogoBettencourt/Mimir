in float side, turn;
uniform float fade;
uniform float next;
out vec4 o;
void main() {
    float a =
        (.05 + .26 * pow(1. - turn, 3.) + next * .08) * fade * (1. - smoothstep(.2, 1., abs(side)));
    o = vec4(vec3(.72, .80, .92) * a, a);
}
