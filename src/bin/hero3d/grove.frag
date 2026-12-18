in vec3 world;
in vec3 pigment;
in float stream;
in vec3 wave;
in vec3 growth;
uniform vec4 player;
uniform vec4 forms;
uniform vec4 grid;
uniform vec4 view;
out vec4 finalColor;

float hash(vec2 p) {
    vec3 q = fract(p.xyx*vec3(.1031,.1030,.0973));
    q += dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2(1.,0.)),f.x),
               mix(hash(i+vec2(0.,1.)),hash(i+vec2(1.)),f.x),f.y);
}

vec3 creek(vec2 p, float t, float depth) {
    // The solved height gradient refracts the bed and reflects the sky.
    vec2 refracted=p+.46*wave.xy;
    float flow=noise(refracted*vec2(1.24,2.85)-vec2(0.,t*.55));
    float edge=depth+.12*flow+.035*wave.z;
    vec3 c=mix(vec3(.29,.79,.71),vec3(.048,.50,.64),smoothstep(.08,2.3,edge));
    float sky=noise(refracted*1.09+vec2(.1,-.12)*t)+.25*flow;
    c+=vec3(.13,.15,.14)*smoothstep(.55,.72,sky);
    float stripe=noise(vec2(refracted.x*2.2,refracted.y*21.-t*1.6)+.84*flow);
    c+=vec3(.56,.52,.46)*smoothstep(.78,.9,stripe)*smoothstep(.15,.7,flow);
    float foam=1.-smoothstep(.012,.034,abs(edge-.09));
    float facing=dot(wave.xy,vec2(-.58,.81));
    float crest=wave.z+facing*.084;
    c+=clamp(facing*1.45,-.14,.16)*vec3(.74,.83,.9);
    foam+=.66*smoothstep(.006,.033,crest)+.25*smoothstep(.075,.21,length(wave.xy));
    c*=1.-.26*smoothstep(.003,.024,-crest);
    return mix(c,vec3(.91,1.,.95),clamp(foam,0.,1.));
}

void main() {
    vec2 p=world.xz;
    float t=player.w;
    vec3 color=pigment;
    if (stream>0.) color=creek(p,t,stream-1.);
    vec2 q=p+vec2(.12*sin(t*.42+p.y),.07*cos(t*.55+p.x));
    float canopy=noise(q*.35)+.26*noise(q*1.36)+.085*noise(q*4.2);
    float shade=smoothstep(.76,.89,canopy)*.55+smoothstep(.88,.91,canopy)*.27;
    color=mix(color,color*vec3(.51,.72,.86)+vec3(.022,.044,.073),shade);
    if (stream>-.1 && stream<0. && world.x>0.) {
        vec3 n=normalize(cross(dFdx(world),dFdy(world)));
        float cliff=1.-smoothstep(.54,.83,abs(n.y));
        float planes=dot(n,normalize(vec3(-.55,.8,-.24)));
        float blocks=noise(p*2.45+world.y*1.16);
        vec3 stone=mix(vec3(.24,.31,.31),vec3(.57,.52,.4),smoothstep(.38,.73,blocks));
        color=mix(color,stone*(.83+.41*planes),cliff*.69);
    }
    if (stream<0.) {
        float ash=noise(p*4.1)*.65+noise(p*17.0)*.35;
        float fibre = stream<-.5 ? .50+.6*pigment.g : 1.0;
        color=mix(color,color*vec3(.57,.83,.96),growth.z*.66);
        color=mix(color,(vec3(.12,.093,.086)+vec3(.22,.17,.14)*ash)*fibre,smoothstep(.0,.91,growth.x));
        float ember=smoothstep(.40,.98,growth.y)*(.22+.78*ash);
        ember+=smoothstep(.12,.6,growth.y)*smoothstep(.56,.84,ash)*growth.x;
        color+=vec3(1.,.20,.025)*ember;
    }
    vec2 delta=p-player.xy;
    float h=player.z;
    float r=grid.z;
    float contact=(1.-smoothstep(.19,1.13,length(delta)/r))*(1.-smoothstep(.0,.53,h));
    vec2 offset=delta-vec2(.41,.24)*(r+h);
    float shadow=1.-smoothstep(.57,1.18+h*.3,length(offset*vec2(.88,1.))/r);
    float occlude=max(contact*.88,shadow*.65/(1.+.65*h))*(1.-smoothstep(.35,.7,world.y-grid.w-h));
    color=mix(color,color*vec3(.22,.35,.53)+vec3(.025,.029,.071),occlude);
    color+=vec3(.38,.11,.025)*forms.z*(1.-smoothstep(.0,2.23*r,length(delta)))/(1.+h);
    vec2 uv=(p-view.xy)*vec2(1.,.75)/view.zw;
    color*=1.-.13*smoothstep(.72,1.5,length(uv));
    finalColor=vec4(color,1.);
}
