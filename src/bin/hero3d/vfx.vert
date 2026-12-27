// Painterly Scheme C+D VFX Vertex Shader:
// Handles soft Gaussian hearth glow, tumbling gold-leaf flakes, sunlit crystalline glints,
// botanical pollen/spore flecks, and curling ink-wash spirit-mist ribbons.
in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal; // packed params: x = kind (0..4), y = seed/phase, z = rot/scrollSpeed
in vec4 vertexColor;

uniform mat4 mvp;
uniform vec4 uTimeInfo; // x = time

out vec2 vUv;        // turned by its rotation already
flat out vec3 vParam; // kind, seed, how its flicker, its tumbling or its drift stands at this moment
out vec4 vCol;

void main() {
    float t = uTimeInfo.x;
    float kind = vertexNormal.x;
    float seed = vertexNormal.y;
    float aux = vertexNormal.z;
    float beat = 0.0;
    vUv = vertexTexCoord;
    if (kind < 0.5) {
        beat = 0.90 + 0.08 * sin(t * 4.8 + seed * 6.283) + 0.05 * sin(t * 11.3 + seed * 15.1);
    } else if (kind < 2.5) {
        vUv = mat2(cos(aux), sin(aux), -sin(aux), cos(aux)) * vUv;
        beat = (kind < 1.5) ? sin(t * 2.7 + seed * 13.7) : 0.62 + 0.38 * sin(t * 3.6 + seed * 19.3);
    } else if (kind > 4.5) {
        vUv = mat2(cos(aux), sin(aux), -sin(aux), cos(aux)) * vUv;
        beat = 0.78 + 0.22 * sin(t * 3.2 + seed * 7.3);
    } else if (kind > 3.5) {
        beat = t * aux;
    }
    vParam = vec3(kind, seed, beat);
    vCol = vertexColor;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
