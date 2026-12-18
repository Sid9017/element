// xy of the upper field are the two bend angles. The lower layer
// carries water displacement in metres, moisture and compression.
in vec3 vertexPosition;
in vec4 vertexColor;
in vec2 vertexTexCoord;
in vec3 vertexNormal; // stalk root for vegetation
uniform mat4 mvp;
uniform sampler2D texture0;
uniform vec4 grid; // size, spacing, contact radius, surface elevation
out vec3 world;
out vec3 pigment;
out float stream;
out vec3 wave;
out vec3 growth;

void main() {
    vec3 p = vertexPosition;
    float flex = vertexTexCoord.x;
    stream = vertexTexCoord.y;
    bool blade = stream < -.5;
    vec2 at = blade ? vertexNormal.xz : p.xz;
    vec2 cell = clamp(at/grid.y+.5*grid.x+.5,vec2(1.5),vec2(grid.x-1.5));
    vec2 uv = cell/vec2(grid.x,2.*grid.x);
    vec2 low = uv+vec2(0.,.5);
    pigment = vertexColor.rgb;
    wave=vec3(0.);
    growth=vec3(0.);
    if (stream>0.) {
        vec2 texel = vec2(1.,.5)/grid.x;
        float h = texture(texture0,low).x;
        p.y+=h;
        float sx=texture(texture0,low+vec2(texel.x,0.)).x-texture(texture0,low-vec2(texel.x,0.)).x;
        float sz=texture(texture0,low+vec2(0.,texel.y)).x-texture(texture0,low-vec2(0.,texel.y)).x;
        wave=vec3(vec2(sx,sz)/(2.*grid.y),h);
    } else if (flex<0.) {
        p.y+=texture(texture0,low).x;
    } else if (stream<0.) {
        vec4 state = texture(texture0,uv);
        vec4 surface = texture(texture0,low);
        growth=vec3(state.zw,surface.y);
        if (blade) {
            vec3 v=p-vertexNormal;
            float stiffness=.82+.28*fract(dot(vertexNormal.xz,vec2(64.26,33.25)));
            float magnitude=length(state.xy);
            vec2 direction=state.xy/max(.001,magnitude);
            float angle=min(1.44,magnitude*stiffness*(.39+.61*flex)+state.z*.51);
            float stub = .09+.20*fract(dot(vertexNormal.xz,vec2(83.33,17.7)));
            float reach=v.y*mix(1.,stub,state.z);
            pigment*=mix(1.,.62,state.z*flex);
            p.xz-=v.xz*state.z*.55;
            p.xz+=direction*reach*sin(angle);
            p.y=vertexNormal.y+reach*cos(angle)*(1.-.83*surface.z);
            // The bright side of a moving blade catches the afternoon light.
            float glint=sin(angle)*(.49-.42*direction.x);
            pigment*=.91+.32*glint*flex+.06*flex;
        }
    }
    world=p;
    gl_Position=mvp*vec4(p,1.);
}
