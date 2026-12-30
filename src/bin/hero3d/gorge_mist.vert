// One of the sheets the mist on the altar is painted on, see `gorge_mist.rs`.
in vec3 vertexPosition;
in vec2 vertexTexCoord; // x: which sheet, 0 at the ground, 1 at the top; y: how high it lies over the ground
uniform mat4 mvp;
uniform mat4 lightVP;
out vec3 world;
out float share;
out float over;
out vec4 vLightSpace;

void main() {
    world = vertexPosition;
    share = vertexTexCoord.x;
    over = vertexTexCoord.y;
    vLightSpace = lightVP * vec4(vertexPosition + vec3(0.0, 0.10, 0.0), 1.0);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
