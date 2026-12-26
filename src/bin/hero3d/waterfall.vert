// Fine high-velocity waterfall & log-trough stream curtain with subtle ripple displacement.
in vec3 vertexPosition;
in vec4 vertexColor;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
uniform mat4 mvp;
uniform vec4 timeFlow; // time, speed, flow, mode: 0 = ribbon, below 0 = a ribbon that has run that far,
                       // 0.25 = a skirt that closes all round; from 1 on plunge foam, which fades until 2
out vec2 uv;
out vec3 world;
out vec3 vNormal;
out float phaseOffset;
flat out vec3 run;     // how far the water has run, how clear it is, mode

void main() {
    run = EACH(vec3(timeFlow.x * timeFlow.y, timeFlow.z, timeFlow.w));
    vec3 p = vertexPosition;
    uv = vertexTexCoord;
    vNormal = normalize(vertexNormal + vec3(0.0001));
    phaseOffset = vertexColor.a;
    float t = timeFlow.x;
    if (timeFlow.w < 0.5) {
        float pin = sin(clamp(uv.y, 0.0, 1.0) * 3.1415926);
        float ripple = sin(uv.y * 24.0 - t * 13.5 + uv.x * 9.0 + phaseOffset * 6.283) * 0.011
                     + cos(uv.y * 39.0 - t * 17.2 - uv.x * 13.0) * 0.006;
        p += vNormal * ripple * pin;
    }
    world = p;
    gl_Position = mvp * vec4(p, 1.0);
}
