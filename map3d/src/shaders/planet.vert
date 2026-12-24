uniform mat4 u_clip;

layout(location = 0) in vec3 position;

out vec3 v_point;

void main() {
    v_point = position;
    gl_Position = u_clip * vec4(position, 1.0);
}
