/// Light scattered by the air along a line of sight, and how much of what is behind it is hidden.
/// `nearest` is the point of the line closest to the planet's centre.
vec4 air_light(vec3 nearest, vec3 ray) {
    float miss = length(nearest);
    // Length of the line of sight inside the air, stopping at the ground.
    float half_chord = sqrt(max(AIR_HEIGHT * AIR_HEIGHT - miss * miss, 0.0));
    float ground_chord = sqrt(max(1.0 - miss * miss, 0.0));
    float longest = sqrt(AIR_HEIGHT * AIR_HEIGHT - 1.0) * 2.0;
    bool hits_ground = miss < 1.0;
    float path = (hits_ground ? half_chord - ground_chord : half_chord * 2.0) / longest;
    // Air thins out with height, so the outer edge fades instead of ending in a line.
    float height = clamp((miss - 1.0) / (AIR_HEIGHT - 1.0), 0.0, 1.0);
    float density = path * (1.0 - height) * (1.0 - height);

    vec3 point = hits_ground ? nearest - ray * ground_chord : nearest;
    float facing = dot(normalize(point), normalize(SUN));
    float strength = density * smoothstep(-0.35, 0.5, facing) * AIR.a;
    return vec4(AIR.rgb * strength, strength * 0.35);
}
