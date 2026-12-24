in vec3 v_point;

out mediump vec4 o_colour;

void main() {
    vec3 ray = normalize(v_point - EYE);
    vec4 air = air_light(EYE - ray * dot(EYE, ray), ray);
    o_colour = vec4(to_srgb(min(air.rgb, 1.0)), air.a);
}
