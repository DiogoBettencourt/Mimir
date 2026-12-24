uniform mat4 u_clip;
/// For orbit lines, which run around the Y axis: the eye in XYZ and half their width in W. 0 in W
/// for anything else.
uniform vec4 u_line;
/// Size of a pixel one unit away.
uniform float u_pixel;

layout(location = 0) in vec3 position;
layout(location = 1) in vec2 place;
layout(location = 2) in float brightness;

out mediump vec2 v_place;
out mediump float v_brightness;

void main() {
    v_place = place;
    v_brightness = brightness;
    vec3 point = position;
    if (u_line.w > 0.0) {
        // Always turned towards the eye, and never so thin that it breaks up into dots. A line
        // that is made wider is made fainter too.
        vec3 to_eye = u_line.xyz - position;
        float half_width = max(u_line.w, 1.1 * u_pixel * length(to_eye));
        vec3 along = cross(vec3(0.0, 1.0, 0.0), position);
        point += normalize(cross(along, to_eye)) * half_width * place.y;
        v_brightness *= mix(1.0, u_line.w / half_width, 0.6);
    }
    gl_Position = u_clip * vec4(point, 1.0);
}
