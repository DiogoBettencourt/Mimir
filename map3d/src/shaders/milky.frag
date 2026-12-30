// The galaxy as a long exposure shows it: an even glow, and dark clouds of dust in front of it.
uniform int face;
uniform float size;
out vec4 o;
void main() {
    vec3 p = facing(face, gl_FragCoord.xy / size * 2. - 1.),
         pole = normalize(vec3(.21, -.81, .546));
    vec3 w = vec3(fbm(p * 2. + 3., 5), fbm(p * 2. + 13., 5), fbm(p * 2. + 27., 5));
    vec3 heart = normalize(cross(pole, vec3(.3, .2, 1.)));
    float lat = dot(p, pole) + w.x * .035, near = dot(p, heart) * .5 + .5,
          wide = mix(.10, .19, near * near);
    float body = exp(-pow(abs(lat) / wide, 1.5)),
          bulge = exp(-(1. - dot(p, heart)) * 9.) * exp(-lat * lat * 22.);
    // Dust in threads that branch off the middle of the band.
    float a = worn(p * 3.2 + w * .8 + 4., 10), b = fbm(p * 7. + w * 2.5, 8);
    float dust = smoothstep(.30, .72, a + b * .55 - abs(lat) * 1.9);
    float thin = smoothstep(.1, .6, a + b - abs(lat) * 1.2);
    vec3 c = mix(vec3(.50, .62, .92), vec3(.98, .80, .66), clamp(near * near + w.y * .5, 0., 1.)) *
             body * (.10 + .12 * near) * (1. + .5 * fbm(p * 9. + w, 5));
    c += bulge * vec3(1., .74, .50) * .30;
    c *= exp(-(dust * 2.1 + thin * .3) * body * vec3(1.2, 1.38, 1.584));
    float gas = smoothstep(.34, .62, fbm(p * 8. + w * 1.2 + 50., 7)) * body;
    c += gas * vec3(.8, .12, .22) * .07;
    c += vec3(.0012, .0015, .0026);
    o = vec4(sqrt(clamp(c, 0., 1.)), 1.);
}
