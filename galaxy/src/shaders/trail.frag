in vec2 q;
uniform vec3 colour;
uniform float force;
out vec4 o;
void main() {
    float across = exp(-q.y * q.y * 5.), heart = exp(-q.y * q.y * 40.);
    float along = q.x * q.x, front = pow(q.x, 24.);
    vec3 light = colour * across * along * .8 + mix(colour, vec3(1.), .7) * heart * along * along;
    // The ship itself, at the end of its trail.
    o = vec4((light + vec3(1.) * across * front * 1.4) * force, 1.);
}
