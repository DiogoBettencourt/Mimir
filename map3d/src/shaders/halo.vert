// The air around a planet: a flat ring through its centre that always faces the eye.
uniform mat4 u_clip;

/// Place on a circle in XY. Z is 0 on the inside of the ring and 1 on the outside.
layout(location = 0) in vec3 corner;

out vec3 v_point;

/// From the side, a ball looks a little larger than a disc of the same radius.
float outline(float radius) {
    return radius / sqrt(1.0 - radius * radius / dot(EYE, EYE));
}

void main() {
    vec3 towards = normalize(EYE);
    vec3 other = abs(towards.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
    vec3 right = normalize(cross(other, towards));
    vec3 up = cross(towards, right);
    // The ground covers the inside. It dips below 1 in places, so the ring starts further in.
    float radius = corner.z > 0.5 ? outline(AIR_HEIGHT) : 0.95;
    v_point = (right * corner.x + up * corner.y) * radius;
    gl_Position = u_clip * vec4(v_point, 1.0);
}
