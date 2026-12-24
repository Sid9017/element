// Painterly Scheme C+D VFX Vertex Shader:
// Handles soft Gaussian hearth glow, tumbling gold-leaf flakes, sunlit crystalline glints,
// botanical pollen/spore flecks, and curling ink-wash spirit-mist ribbons.
in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal; // packed params: x = kind (0..4), y = seed/phase, z = rot/scrollSpeed
in vec4 vertexColor;

uniform mat4 mvp;

out vec2 vUv;
out vec3 vParam;
out vec4 vCol;

void main() {
    vUv = vertexTexCoord;
    vParam = vertexNormal;
    vCol = vertexColor;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
