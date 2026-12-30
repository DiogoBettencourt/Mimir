uniform vec4 lens;
uniform vec3 ahead, side, above;
vec4 seen(vec3 p) {
    float depth = dot(p, ahead);
    return vec4(vec2(dot(p, side), dot(p, above)) * lens.xy + lens.zw * depth, 0., depth);
}
