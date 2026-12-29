// The land of the players, flat in the disc like a sheet of coloured fog. When something is taken,
// the new colours wash over the old ones from where it happened.
in vec3 ray;
uniform sampler2D was, now, noise;
uniform vec3 eye;    // on the map, and how high above it, in widths of the map
uniform vec2 centre; // where it happened
uniform float wave, time;
uniform float ring, heat;   // a shock across the galaxy, and how hot new land still is
uniform float flash, pulse; // everywhere at once, and only on land
uniform vec3 colour;        // of the winner
out vec4 o;

float bump(float x) { return exp(-x * x); }

void main() {
    vec3 light = mix(colour, vec3(1.), .6) * flash;
    o = vec4(light, 1.);
    float down = ray.y < -1e-4 ? -eye.z / ray.y : -1.;
    if (down <= 0.) return;
    vec2 p = eye.xy + ray.xz * down;
    float away = distance(p, centre);
    float torn = texture(noise, p * 2.1).g;
    light += mix(colour, vec3(1.), .4) * bump((away - ring) / (.008 + .05 * ring)) * heat * exp(-ring * 2.6) * (.15 + .75 * torn * torn);
    o = vec4(light, 1.);
    vec2 q = abs(p - .5);
    if (max(q.x, q.y) > .5) return;
    vec2 wind = vec2(time * .004, -time * .003);
    vec2 slow = texture(noise, p * 3.5 + wind).rg, fast = texture(noise, p * 9. - wind * 2.).rg;
    // Ragged like a cloud, not like a drawing.
    vec2 at = p + (slow - .5) * .02 + (fast - .5) * .009;
    vec4 old = texture(was, at), new = texture(now, at);
    float r = away + (fast.r - .5) * .03;
    vec4 land = mix(old, new, smoothstep(wave, wave - .03, r));
    float inside = smoothstep(.5, .58, land.a), safe = smoothstep(.52, .95, land.a);
    float cloud = slow.g * .55 + fast.r * .45;
    float lit = inside * (.2 + .5 * cloud * cloud + .12 * safe) + bump((land.a - .515) / .03) * .42;
    vec3 ground = land.rgb * land.rgb * lit * (1. + pulse * 1.6) + mix(land.rgb, vec3(1.), .35) * inside * pulse * .22;
    // The edge of the wave burns where it changes something.
    vec3 change = abs(old.rgb * smoothstep(.45, .55, old.a) - new.rgb * smoothstep(.45, .55, new.a));
    float burns = min(dot(change, vec3(1.)) * 1.5, 1.) * bump((r - wave) / .011);
    ground += mix(new.rgb, vec3(1.), .6) * burns * 1.5;
    // What was just taken glows, and cools down.
    float fresh = min(dot(change, vec3(1.)) * 1.5, 1.) * step(r, wave) * heat;
    ground += mix(new.rgb, vec3(1., .9, .75), heat * .6) * fresh * (.35 + .5 * cloud);
    float edge = smoothstep(.5, .42, max(q.x, q.y));
    o = vec4(light + ground * edge, 1.);
}
