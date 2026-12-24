/// Colours are worked out as linear light, but the screen expects sRGB.
mediump vec3 to_srgb(mediump vec3 colour) {
    mediump vec3 bright = 1.055 * pow(colour, vec3(1.0 / 2.4)) - 0.055;
    return mix(bright, colour * 12.92, vec3(lessThan(colour, vec3(0.0031308))));
}
