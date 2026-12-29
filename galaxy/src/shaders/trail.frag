in vec2 q;
uniform vec3 colour;
uniform float force;
out vec4 o;
void main() {
    float across = exp(-q.y * q.y * 5.), heart = exp(-q.y * q.y * 40.);
    float along = q.x * q.x;
    o = vec4((colour * across * along * .8 + mix(colour, vec3(1.), .7) * heart * along * along) * force, 1.);
}
