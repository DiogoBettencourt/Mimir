// A tear in space, from one side of the sky to the other, that the light of the warp shines through.
uniform int face;
uniform float size;
out vec4 o;
void main() {
    vec3 p = facing(face, gl_FragCoord.xy / size * 2. - 1.),
         w = vec3(fbm(p * 1.7 + 3., 6), fbm(p * 1.7 + 13., 6), fbm(p * 1.7 + 27., 6));
    float lat =
              dot(p, normalize(vec3(.21, -.81, .546))) + w.x * .27 + fbm(p * 6. + w * 2., 6) * .055,
          wide = .75 + .8 * fbm(p * 1.4 + 40., 3), l = lat / wide,
          veins = ridges(p * 2.6 + w * 1.9, 8), fine = ridges(p * 7. + w * 3., 6);
    float body = exp(-l * l * 30.), halo = exp(-l * l * 7.),
          tear = exp(-abs(l) * (30. - 12. * fine)) * smoothstep(.12, .62, veins + .12),
          dark = smoothstep(.1, .45, fbm(p * 4.4 + w * 2.4 + 9., 7) + .1);
    vec3 c = vec3(.44, .045, .09) * halo * (.25 + .9 * veins) +
             vec3(.40, .10, .50) * body * (.15 + 1.25 * veins * veins) +
             vec3(.10, .42, .46) * body * pow(fine, 2.) * smoothstep(.0, .35, w.y + .08) * .9;
    c *= 1. - .7 * dark * (1. - tear);
    c += vec3(1., .62, .86) * tear * .85;
    c += vec3(.045, .05, .075) * (.4 + w.z);
    o = vec4(sqrt(clamp(c * .8, 0., 1.)), 1.);
}
