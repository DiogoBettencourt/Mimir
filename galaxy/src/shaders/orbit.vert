// The way of a planet around its star.
uniform vec3 place;
uniform float far;
void main() {
    float turn = float(gl_VertexID) / 128. * 6.2831853;
    gl_Position = seen(place + vec3(sin(turn), 0., cos(turn)) * far);
}
