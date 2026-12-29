// The light of all stars that are too faint or too many to draw one by one, and the dust in front
// of it. It walks along each ray through the same map that the stars are made from. Lengths are in
// thousands of light years.
in vec3 ray;
uniform vec3 eye;
uniform sampler2D map, noise, zones;
uniform float steps, most, zoned;
out vec4 o;

const float DISC = 2.6;
const vec3 BULGE = vec3(11., 5.2, 6.);

float grain() {
    return fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715))));
}

void main() {
    vec3 d = normalize(ray);
    // Where the ray enters and leaves the space that has stars: between two planes, and in a tube.
    float tall = BULGE.y * .8;
    vec2 flat_ = (vec2(-tall, tall) - eye.y) / (abs(d.y) < 1e-4 ? 1e-4 : d.y);
    float enter = max(min(flat_.x, flat_.y), 0.), leave = max(flat_.x, flat_.y);
    float a = dot(d.xz, d.xz), b = dot(eye.xz, d.xz), c = dot(eye.xz, eye.xz) - 55. * 55.;
    float square = b * b - a * c;
    o = vec4(0., 0., 0., 1.);
    if (square <= 0.) return;
    enter = max(enter, (-b - sqrt(square)) / a);
    leave = min(leave, (-b + sqrt(square)) / a);
    if (leave <= enter) return;

    vec3 light = vec3(0.);
    float clear = 1., length_ = leave - enter, before = 0., shift = grain();
    for (float i = 0.; i < steps; i++) {
        // Shorter steps close to the eye.
        float share = (i + shift) / steps, next = mix(share, share * share, .55);
        float size = length_ * (next - before);
        vec3 p = eye + d * (enter + length_ * next);
        before = next;
        vec2 at = p.xz / 131.072 + .5;
        float disc = texture(map, at).r;
        disc *= disc * most;
        // Four sizes of clouds, from a whole arm down to a nebula.
        vec2 cloud = texture(noise, p.xz * .031).rg, wisp = texture(noise, p.xz * .11 + p.y * vec2(.21, .13)).rg,
             fine = texture(noise, p.zx * .43 + p.y * vec2(.5, .71)).rg;
        float lumps = cloud.r * .4 + wisp.g * .35 + fine.r * .25;
        float veil = cloud.g * .35 + wisp.r * .35 + fine.g * .3;
        float high = max(1. - p.y * p.y / (DISC * DISC), 0.);
        high *= high; high *= high;
        vec3 q = p / BULGE;
        float r = dot(q, q), rest = max(1. - r, 0.);
        float bulge = rest * rest * rest / (1. + 55. * r);
        // Dust lies in a thin layer, in ragged lanes along the arms.
        float lanes = smoothstep(.47, .66, veil);
        float thin = exp(-abs(p.y) * 7.);
        float dust = thin * (min(disc, 1.6) * (.12 + 2.6 * lanes) + .5 * lanes * smoothstep(.3, .1, r) * smoothstep(.0, .04, r));
        float young = smoothstep(.35, 1.4, disc);
        vec3 stars = disc * high * (.12 + 2.6 * smoothstep(.36, .72, lumps)) *
            mix(vec3(1., .78, .58), vec3(.60, .76, 1.08), young);
        // Glowing gas where stars are born.
        float gas = young * thin * smoothstep(.60, .74, wisp.g * .5 + fine.r * .5);
        light += clear * size * (stars * .04 + bulge * vec3(1., .75, .48) * .8 +
            gas * vec3(1., .22, .36) * .55);
        clear *= exp(-size * dust * 1.9);
    }
    // Square roots keep faint light smooth in eight bits.
    // Eyes get used to the light: the closer to the disc, the more of it is around them.
    light *= mix(1.1, .16, smoothstep(80., 1., abs(eye.y)) * smoothstep(50., 30., length(eye.xz)));
    // Bright places level off long before they are white, and keep their colour.
    vec3 seen = light / (1. + dot(light, vec3(.3, .5, .2)) / .2);
    // The zones of the setting lie flat in the middle of the disc, for a view from outside.
    float down = -eye.y / (abs(d.y) < 1e-4 ? 1e-4 : d.y);
    if (zoned > 0. && down > 0.) {
        vec2 p = eye.xz + d.xz * down;
        vec4 zone = texture(zones, p / 131.072 + .5);
        // A rift is stronger than anything else, and frayed.
        float torn = smoothstep(.62, 1., zone.a), frayed = texture(noise, p * .06).g + texture(noise, p * .17).r - .5;
        float strength = pow(min(zone.a, .6), 1.5) * .25 + torn * max(frayed - .1, 0.) * .5;
        seen += zone.rgb * strength * zoned * smoothstep(57., 44., length(p));
    }
    o = vec4(sqrt(seen) + (shift - .5) / 255., 1.);
}
