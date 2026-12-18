in vec3 vertexPosition;
out vec2 uv;
void main(){gl_Position=vec4(vertexPosition,1.);uv=vertexPosition.xy*.5+.5;}
