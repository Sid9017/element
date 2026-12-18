in vec3 vertexPosition;
in vec3 vertexNormal;
in vec2 vertexTexCoord;
in vec4 vertexColor;
uniform mat4 mvp;
uniform vec4 clockPass;
uniform vec4 ripple;
out vec3 world;
out vec3 faceUV;
out vec3 color;
out vec3 normal;
flat out int mat;
float wave(vec2 p, float t){
    float r=distance(p,ripple.xy);
    float d=r-ripple.z;
    return .025*sin(3.2*p.x+2.2*p.y+t*2.)+.017*cos(6.2*p.y+t*3.)
        +.012*sin(4.7*p.x+6.5*p.y+t*2.)+ripple.w*exp(-d*d*3.)*cos(d*11.);
}
void main(){
    float t=clockPass.x;
    vec3 p=vertexPosition;
    vec3 n=vertexNormal;
    mat=int(vertexTexCoord.x+.5);
    color=vertexColor.rgb;
    faceUV=vec3((vertexTexCoord.x-float(mat))*4.,vertexTexCoord.y,vertexColor.a);
    if(mat==10){
        float gust=sin(p.x*1.6+p.z*1.36+t*2.2)+.5*sin(3.*p.z-1.2*t);
        p.xz+=vertexTexCoord.y*vec2(-.081-.12*gust+.038*sin(p.x*9.+t*5.),.04*gust);
        color*=1.+.12*gust*vertexTexCoord.y;
    }
    if(mat==5 || mat==13){
        p.x+=.007*sin(3.*p.y+t*1.85+p.z)*min(4.,abs(p.y));
    }
    if(mat==4){
        float w=wave(p.xz,t);
        n=vec3(w-wave(p.xz+vec2(.035,0.),t),.035,w-wave(p.xz+vec2(0.,.035),t));
        p.y+=w;
    }
    world=p;
    normal=normalize(n);
    gl_Position=mvp*vec4(p,1.);
    if(clockPass.y>.5 && (mat==9 || mat==6 || mat==11)) gl_Position=vec4(2.,2.,2.,1.);
}
