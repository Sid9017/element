// What the blades of the meadow and the ground painted under them share.
const vec2 CAMERA_SIDE = vec2(0.310, 0.951); // level direction from Hero towards the camera
const float CARPET = 8.0;                    // metres one repeat of the painted carpet covers
const float CARPET_HEIGHT = 0.60;            // metres its brightest height stands for
const float PLOTS = 48.0;                    // metres one repeat of the plots covers

// The grass of a spot in the valley, before its patches and the light.
HALF vec3 meadowTone(vec3 at) {
    HALF vec3 foothill = vec3(0.290, 0.462, 0.204);
    HALF vec3 forest = vec3(0.232, 0.384, 0.216);
    HALF vec3 alpine = vec3(0.540, 0.462, 0.232);
    HALF vec3 slate = vec3(0.500, 0.560, 0.600);
    HALF vec3 grass = mix(foothill, forest, smoothstep(21.0, 31.0, at.y));
    grass = mix(grass, alpine, smoothstep(51.0, 61.0, at.y));
    grass = mix(grass, slate, smoothstep(78.0, 87.0, at.y));
    // Sun-bleached silvergrass in the north-west wing
    HALF float silver = (1.0 - smoothstep(-48.0, -18.0, at.x)) * (1.0 - smoothstep(-68.0, -36.0, at.z)) * (1.0 - smoothstep(26.0, 36.0, at.y));
    return mix(grass, vec3(0.480, 0.490, 0.240), silver * 0.55);
}

// `tone` runs from the deep blue-green clumps (0) to the light patches (1).
HALF vec3 meadowPatch(HALF vec3 grass, HALF float tone) {
    return grass * mix(vec3(0.62, 0.76, 0.98), vec3(1.40, 1.24, 1.12), tone);
}

// Position of a blade's point above its root: `along` its length `size`, leaning by `bend` (tangent).
vec3 meadowBlade(float along, float size, vec2 bend, vec2 across) {
    vec2 lean = bend * (0.30 + 0.70 * along);
    vec3 at = vec3(lean.x, 1.0, lean.y) * (along * size * inversesqrt(1.0 + dot(lean, lean)));
    return at + vec3(across.x, 0.0, across.y);
}
