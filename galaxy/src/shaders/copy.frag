// Puts the haze, which is painted with few pixels, behind the stars.
in vec2 place;
uniform sampler2D haze;
uniform float dim;
uniform vec3 flash; // of a battle
out vec4 o;
void main() {
    vec2 s = 1. / vec2(textureSize(haze, 0));
    vec3 c = texture(haze, place).rgb * .4;
    c += texture(haze, place + s * vec2(1.1, .4)).rgb * .15;
    c += texture(haze, place + s * vec2(-1.1, -.4)).rgb * .15;
    c += texture(haze, place + s * vec2(-.4, 1.1)).rgb * .15;
    c += texture(haze, place + s * vec2(.4, -1.1)).rgb * .15;
    float g = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))) - .5;
    o = vec4(pow(c, vec3(1.25)) * dim + vec3(.012, .011, .014) + flash + g / 255., 1.);
}
