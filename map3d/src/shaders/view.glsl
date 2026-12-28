// Puts a place on the map onto the screen. See `Camera` in camera.rs.
uniform vec3 eye, right, up, ahead;
uniform vec4 lens;
uniform vec2 screen;
vec4 put(vec3 w) {
    vec3 d = w - eye;
    float z = dot(d, ahead);
    return vec4(dot(d, right) * lens.x + z * lens.z, dot(d, up) * lens.y + z * lens.w, 0., z);
}
