// Depth of the ground alone, laid down before the costly paint of `grove.frag`.
in vec3 vertexPosition;
in vec4 vertexColor;
in vec2 vertexTexCoord;
uniform mat4 mvp;
out vec3 world;
out float foot;
invariant gl_Position;

void main() {
    world = vertexPosition;
    foot = vertexPosition.y - (1.0 - vertexColor.a) * 16.0;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
    // A hair behind the painted surface, so that the paint always wins.
    gl_Position.z += 0.00001 * gl_Position.w;
    // `grove.vert` moves water, what floats on it and leaves: their depth is not known here, so they are left out.
    if (vertexTexCoord.y > 0.0 || vertexTexCoord.x < 0.0 || vertexTexCoord.y < -0.36) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    }
}
