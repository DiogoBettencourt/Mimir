// The land of the players, flat in the disc like a sheet of coloured fog. When something is taken,
// the new colours wash over the old ones from where it happened.
in vec3 ray;
uniform sampler2D was, now, noise;
uniform vec3 eye;    // on the map, and how high above it, in widths of the map
uniform vec2 centre; // where it happened
uniform float wave, time, strength;
out vec4 o;

float bump(float x) { return exp(-x * x); }

void main() {
    o = vec4(0., 0., 0., 1.);
    float down = ray.y < -1e-4 ? -eye.z / ray.y : -1.;
    if (down <= 0.) return;
    vec2 p = eye.xy + ray.xz * down;
    vec2 q = abs(p - .5);
    if (max(q.x, q.y) > .5) return;
    vec2 wind = vec2(time * .004, -time * .003);
    vec2 slow = texture(noise, p * 1.3 + wind).rg, fast = texture(noise, p * 4.7 - wind * 2.).rg;
    // Ragged like a cloud, not like a drawing.
    vec2 at = p + (slow - .5) * .055 + (fast - .5) * .016;
    vec4 old = texture(was, at), new = texture(now, at);
    float r = distance(p, centre) + (fast.r - .5) * .03;
    vec4 land = mix(old, new, smoothstep(wave, wave - .03, r));
    float inside = smoothstep(.5, .58, land.a), safe = smoothstep(.52, .95, land.a);
    float cloud = slow.g * .55 + fast.r * .45;
    float lit = inside * (.09 + .5 * cloud * cloud + .12 * safe) + bump((land.a - .515) / .03) * .42;
    vec3 light = land.rgb * land.rgb * lit;
    // The edge of the wave burns where it changes something.
    vec3 change = abs(old.rgb * smoothstep(.45, .55, old.a) - new.rgb * smoothstep(.45, .55, new.a));
    float burns = min(dot(change, vec3(1.)) * 1.5, 1.) * bump((r - wave) / .011);
    light += mix(new.rgb, vec3(1.), .55) * burns * 1.1;
    float edge = smoothstep(.5, .42, max(q.x, q.y));
    o = vec4(light * strength * edge, 1.);
}
