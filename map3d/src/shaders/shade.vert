// A ship as its star sees it, for its own shadows.
layout(location = 0) in vec3 spot;
uniform mat3 onto;
uniform vec3 heart;
void main() {
    vec3 p = onto * (spot - heart);
    gl_Position = vec4(p.xy, -p.z, 1.);
}
