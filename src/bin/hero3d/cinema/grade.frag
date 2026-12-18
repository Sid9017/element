uniform sampler2D texture0;
uniform vec4 lens; // aperture, exposure, fade, time
in vec2 uv;
out vec4 finalColor;
void main() {
    vec4 a=texture(texture0,uv);
    vec2 px=1./vec2(textureSize(texture0,0));
    float coc=smoothstep(.009,.24,abs(a.a-.5))*lens.x;
    vec3 sum=a.rgb*2.,glow=vec3(0.);
    float total=2.,occ=0.;
    for(int i=0;i<24;i++){
       float fi=float(i)+.5;
       float theta=fi*2.399963;
       vec2 ray=vec2(cos(theta),sin(theta))*sqrt(fi/24.);
       vec2 delta=px*ray;
       vec4 tap=texture(texture0,uv+delta*(coc+.86));
       float wt=1.-.91*smoothstep(.009,.044,tap.a-a.a);
       wt*=1.+smoothstep(.71,.99,max(tap.r,max(tap.g,tap.b)))*1.29;
       sum+=tap.rgb*wt;total+=wt;
       vec4 halo=texture(texture0,uv+delta*(px.y<.002?17.:9.));
       float d=halo.a-a.a;
       occ+=smoothstep(.002,.012,d)*(1.-smoothstep(.019,.068,d));
       glow+=halo.rgb*smoothstep(.76,.985,max(halo.r,max(halo.g,halo.b)));
    }
    // The nearer side owns the silhouette. Limit ink to in-focus edges
    // so mountains, roofs and unimportant grass melt into the painted layers.
    vec3 c=sum/total;
    float edge=0.;
    for(int j=0;j<8;j++){
        float phi=float(j)*.78539816;
        vec2 offset=px*vec2(cos(phi),sin(phi))*max(1.12,.0024/px.y);
        float jump=a.a-texture(texture0,uv+offset).a;
        edge=max(edge,smoothstep(.008,.036,jump));
    }
    edge*=1.-smoothstep(.046,.142,abs(a.a-.5));
    c=mix(c,c*vec3(.26,.32,.41)+vec3(.023,.033,.045),edge*.714);
    c*=1.-.52*occ/24.;
    c+=glow*.143/24.;
    // A little sun diffusion in the gaps left by the canopy. It stays
    // behind foreground faces and fades as the gorge enters twilight.
    float light=1.-smoothstep(30.,38.,lens.w)+smoothstep(47.8,48.1,lens.w)
        -smoothstep(57.7,58.,lens.w)+smoothstep(74.8,78.9,lens.w);
    float coord=uv.x-.26*uv.y+.024*cos(.55*lens.w);
    float dapple=sin(coord*28.)*.31+cos(coord*57.)*.26+.16*sin(coord*89.);
    float shafts=.5+.5*smoothstep(-.21,.29,dapple);
    c+=vec3(.119,.105,.061)*shafts*pow(uv.y,1.55)*light*(1.-smoothstep(.366,.664,a.a));
    c*=lens.y;
    float luma=dot(c,vec3(.23,.68,.09));
    c=mix(vec3(luma),c,.94);
    c+=vec3(-.007,.019,.033)*(1.-smoothstep(.08,.47,luma));
    c+=vec3(.021,.002,-.013)*smoothstep(.33,.92,luma);
    c=clamp(c,0.,1.);
    c=mix(c,c*c*(3.-2.*c),.24);
    c+=vec3(.012,.019,.024)*(1.-c);
    c*=1.-.21*smoothstep(.12,.59,dot(uv-.5,uv-.5));
    float grain=fract(52.982*fract(dot(gl_FragCoord.xy+floor(lens.w*24.),vec2(.06711,.005838))));
    finalColor=vec4((c+.013*(grain-.5))*lens.z,1.);
}
