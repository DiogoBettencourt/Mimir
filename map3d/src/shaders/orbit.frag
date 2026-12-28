in float side, turn;
uniform float fade;
uniform float next;
out vec4 o;
void main() {
    float a = (.035 + .34 * pow(1. - turn, 4.) + next * .08) * fade *
              (1. - smoothstep(.25, 1., abs(side)));
    o = vec4(vec3(.86, .72, .5) * a, a);
}
