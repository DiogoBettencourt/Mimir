// The ground with its clouds and air, all in one go. Drawing them as see-through shells on top
// would make a phone work out every pixel three times. SHOW_CLOUDS and SHOW_AIR are set when a
// program is built, so that anything turned off costs nothing.
uniform samplerCube u_colour_map;
uniform samplerCube u_normal_map;
uniform samplerCube u_cloud_map;

in vec3 v_point;

out mediump vec4 o_colour;

vec3 turn(vec3 p, vec2 angle) {
    return vec3(angle.x * p.x + angle.y * p.z, p.y, angle.x * p.z - angle.y * p.x);
}

void main() {
    mediump vec4 ground = texture(u_colour_map, v_point);
    mediump vec4 slope = texture(u_normal_map, v_point);

    vec3 ray = normalize(v_point - EYE);
    mediump vec3 to_star = normalize(SUN - v_point);
    mediump vec3 up = normalize(v_point);
    mediump vec3 normal = normalize(slope.xyz * 2.0 - 1.0);

    mediump float height_of_star = dot(up, to_star);
    mediump float day = smoothstep(-0.12, 0.2, height_of_star);
    mediump float sunlight = max(dot(normal, to_star), 0.0) * day;
    const mediump vec3 STARLIGHT = vec3(0.018, 0.022, 0.035);
    mediump vec3 colour = ground.rgb * (sunlight * vec3(1.75, 1.62, 1.45) + STARLIGHT);

    mediump vec3 half_way = normalize(to_star - ray);
    mediump float highlight = pow(max(dot(normal, half_way), 0.0), 60.0);
    colour += slope.a * highlight * day * vec3(0.55, 0.5, 0.42);
    colour += GLOW.rgb * ground.a * mix(1.0, GLOW.a, day);
    // Bright spots fade towards white instead of being cut off.
    colour = 1.0 - exp(-1.35 * colour);

#if defined(SHOW_CLOUDS) || defined(SHOW_AIR)
    vec3 nearest = EYE - ray * dot(EYE, ray);
#endif

#ifdef SHOW_CLOUDS
    // Clouds float above the ground, so they shift against it when seen from the side.
    float chord = sqrt(max(CLOUD_HEIGHT * CLOUD_HEIGHT - dot(nearest, nearest), 0.0));
    vec3 cloud_point = nearest - ray * chord;
    // Two layers that drift at different speeds, so that clouds form and break up.
    mediump float lower = texture(u_cloud_map, turn(cloud_point, CLOUD_TURNS.xy)).r;
    mediump float upper = texture(u_cloud_map, turn(cloud_point, CLOUD_TURNS.zw)).g;
    mediump float density = lower * 0.65 + upper * 0.35;
    mediump float edge = 1.0 - CLOUD.a;
    mediump float cover = smoothstep(edge, edge + 0.3, density) * 0.92;
    mediump float light = smoothstep(-0.15, 0.7, height_of_star) * 0.95 + 0.03;
    // Thick cloud is a little darker in the middle, which gives it some depth.
    mediump float shade = 1.0 - 0.25 * smoothstep(edge + 0.2, edge + 0.5, density);
    colour = mix(colour, CLOUD.rgb * light * shade, cover);
#endif

#ifdef SHOW_AIR
    mediump vec4 air = air_light(nearest, ray);
    colour = air.rgb + colour * (1.0 - air.a);
#endif

    o_colour = vec4(to_srgb(min(colour, 1.0)), 1.0);
}
