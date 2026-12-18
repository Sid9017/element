in vec3 world;
in vec3 color;
in vec3 normal;
flat in int mat;
uniform vec4 eyeFocus;
uniform vec4 sunSize;
uniform vec4 centerDusk;
uniform vec4 clockPass;
uniform vec4 lantern;
uniform sampler2D texture0;
uniform sampler2D texture1;
uniform sampler2D texture2;
uniform vec4 surface; // reflection plane, viewport width and height, landscape row
out vec4 finalColor;

float hash(vec2 uv){
    vec3 p=fract(vec3(uv.xyx)*vec3(.1031,.1030,.0973));
    p+=dot(p,p.yzx+33.33);
    return fract((p.x+p.y)*p.z);
}
float noise(vec2 uv){
    vec2 a=floor(uv),b=fract(uv);
    b=b*b*(3.-2.*b);
    return mix(mix(hash(a),hash(a+vec2(1,0)),b.x),
               mix(hash(a+vec2(0,1)),hash(a+1.),b.x),b.y);
}
float visibility(vec3 p,vec3 L,vec3 n){
    vec3 u=normalize(cross(vec3(0,1,0),L)),v=cross(L,u);
    vec3 diff=p-centerDusk.xyz;
    vec2 uv=vec2(dot(diff,u),dot(diff,v))/sunSize.w+.5;
    if(min(uv.x,uv.y)<.003 || max(uv.x,uv.y)>.997) return 1.;
    float angular=clamp(dot(n,L),.02,1.);
    float bias=.004+sunSize.w*.00094*min(4.,sqrt(1.-angular*angular)/angular);
    float z=(36.-dot(diff,L)-.05-bias)/119.95;
    vec2 px=1./vec2(textureSize(texture0,0));
    float s=0.;
    for(int i=0;i<12;i++){
        float a=float(i)*2.39996;
        vec2 tap=uv+vec2(cos(a),sin(a))*sqrt(float(i))*.61*px;
        vec2 enc=texture(texture0,tap).rg;
        s+=smoothstep(-.000028,.000028,enc.x+enc.y/255.-z);
    }
    float fade=smoothstep(.416,.49,max(abs(uv.x-.5),abs(uv.y-.5)));
    return mix(s/12.,1.,fade);
}
void main(){
    float t=clockPass.x;
    float night=centerDusk.w;
    float depth=1./gl_FragCoord.w;
    vec3 p=world;
    if(clockPass.w<0. && mat!=9 && (p.y<surface.x-.025 || mat==4))discard;
    vec3 V=normalize(eyeFocus.xyz-p);
    vec3 L=sunSize.xyz;
    vec3 N=normalize(normal);
    if(dot(V,N)<0. && mat!=10 && mat!=4)N=-N;
    vec3 H=normalize(V+L);
    float rim=1.-clamp(dot(V,N),0.,1.);
    vec3 daySun=vec3(1.,.853,.62);
    vec3 warm=mix(daySun,vec3(1.,.64,.405),night);
    vec3 fog=mix(vec3(1.,.848,.637),vec3(.265,.37,.52),night);
    float toSun=max(dot(-V,normalize(vec3(-.13,.201,-1.))),0.);
    if(mat==9){
        // Intersect a world-space matte at the back of the valley. Both the
        // reflection camera and the main camera see the same mountain pass.
        float travel=(eyeFocus.z+23.)/max(.16,V.z);
        vec2 hit=eyeFocus.xy-V.xy*travel;
        vec2 uv=clamp(vec2(.51+hit.x/66.,.727-hit.y/16.7),.003,.997);
        uv.y=(surface.w+uv.y)*.2;
        vec3 paint=texture(texture2,uv).rgb;
        paint=mix(paint,paint*vec3(.52,.69,.86),night*.6);
        paint+=vec3(.88,.64,.36)*(.237*pow(toSun,54.))*(1.-night);
        finalColor=vec4(paint,0.);return;
    }
    vec2 stone=p.xz+p.y*vec2(.73,.36);
    float grit=noise(stone*33.+p.y*9.);
    float pores=noise(stone*110.);
    float wear=noise(stone*4.2+.68*grit);
    vec3 albedo=color;
    float spec=.0,shine=22.;
    if(mat==1){
        float a=abs(N.x)>.7?p.z:p.x;
        float b=abs(N.y)>.6?p.z:p.y;
        if(abs(N.y)<.6 && abs(N.z)>.6){a=p.x;b=p.y;}
        vec2 q=vec2(a*1.63,b*27.);
        float grain=noise(q+noise(q*vec2(.5,.14))*1.35);
        albedo*=.58+.53*grain+.14*noise(q*4.)+.18*pores+.11*wear;
        albedo=mix(albedo,vec3(.29,.185,.115),.38*smoothstep(.65,.96,wear));
        albedo*=1.-.53*smoothstep(.74,.96,noise(q*vec2(.37,1.2)+grain));
        spec=.028;
    } else if(mat==2){
        albedo*=.875+.089*grit+.091*wear+.052*pores;
        albedo*=1.-.27*smoothstep(.94,1.,pores)*smoothstep(.61,.9,grit);
        spec=.16;shine=72.;
    } else if(mat==20){
        // Fired celadon. Mineral streaks gather in the hollows of the relief.
        float dust=noise(stone*9.+grit*.23);
        float streak=noise(vec2(18.*stone.x,stone.y*4.)+wear*.72);
        float veins=smoothstep(.37,.68,dust)*smoothstep(.67,.86,streak);
        albedo*=.73+.26*wear+.149*dust+.102*pores+.067*grit;
        albedo=mix(albedo,vec3(.5,.316,.133),veins*.31);
        albedo*=.89+.11*smoothstep(.0,.3,abs(streak-.453));
        spec=.29;shine=96.;
    } else if(mat==3){
        spec=.77;shine=59.;albedo*=.87;
    } else if(mat==4){
        vec2 q=p.xz+.42*N.xz;
        float stripes=noise(vec2(q.x*1.2,q.y*18.+t*1.65)+noise(q*1.3+t*.24));
        albedo=mix(vec3(.045,.43,.53),vec3(.25,.73,.70),.54+.45*sin(p.y*11.+2.*noise(q*.56)));
        albedo+=vec3(.37,.33,.22)*smoothstep(.79,.89,stripes);
        spec=.82;shine=100.;
    } else if(mat==13){
        float tuft=noise(stone*5.+p.y*3.);
        albedo*=.48+.54*tuft+.33*grit+.22*wear;
        albedo*=.77+.35*pores;
        albedo+=vec3(.038,.053,.018)*smoothstep(.55,.93,tuft);
    } else if(mat==19){
        float node=fract((p.y+.48*p.x+.25*p.z)*3.);
        albedo*=.69+.24*wear+.16*grit+.25*smoothstep(.85,.98,node);
    } else if(mat==7 || mat==8 || mat==14 || mat==15 || mat==17) {
        vec2 q=p.xz+.41*p.y;
        albedo*=.51+.35*noise(q*2.4)+.25*grit+.21*wear+.16*pores;
        if(mat==7 || mat==15)albedo=mix(albedo,vec3(.225,.31,.091),.73*smoothstep(.56,.93,wear+.13*grit)*max(N.y,0.));
        if(mat==17)albedo+=vec3(.92,.206,.028)*smoothstep(.66,.92,grit)*max(0.,sin(p.x*2.-t*2.))*.52;
        if(mat==8){
            vec2 x=q*1.46+.19*noise(q*4.);
            vec2 d=floor(x);float a=5.,b=6.;
            for(int i=-1;i<=1;i++)for(int j=-1;j<=1;j++){
                vec2 r=vec2(i,j);
                float h=length(r+vec2(hash(d+r),hash(d+r+17.))-fract(x));
                b=min(max(a,h),b);a=min(a,h);
            }
            albedo*=.46+.54*smoothstep(.004,.051,b-a);
            albedo*=.78+.19*grit+.21*noise(q*77.);
        }
    }else if(mat==12){spec=.46;shine=90.;}
    if(mat>=21)albedo=facePaint(color,mat,t);
    float direct=clamp(dot(N,L),0.,1.);
    float visible=visibility(p,L,N);
    float pattern=noise(p.xz*.86+p.y*.32+vec2(.08*cos(t),.12*sin(t*.6+p.x)))+.32*noise(p.xz*3.5);
    float filtered=mix(1.,.36,clockPass.z*smoothstep(.66,.92,pattern));
    float sun=visible*filtered;
    // The three-value ramp keeps a defined shadow shape even in the evening.
    // Cast shadows, leaf movement and bounce light still respond to world space.
    bool cel=mat==0||mat==2||mat==3||mat==5||mat==12||mat>=20;
    vec3 key=normalize(vec3(-.48,.81,.53));
    float incidence=dot(N,key);
    float base=smoothstep(-.155,-.117,incidence);
    float highKey=smoothstep(.735,.77,incidence);
    float turn=smoothstep(.12,.17,dot(N,L));
    float band=.66*base+.34*highKey;
    vec3 shadowInk=mix(vec3(.658,.61,.667),vec3(.435,.508,.658),night);
    vec3 paper=mix(vec3(1.054,1.003,.953),vec3(.728,.797,.884),night);
    float litInk=clamp(.122+.776*band+sun*(.10+.21*turn),0.,1.);
    vec3 c=albedo*mix(shadowInk,paper,litInk);
    if(cel){
        c+=albedo*vec3(.12,.076,.021)*turn*sun;
        c+=albedo*vec3(.019,.075,.098)*smoothstep(.36,.89,-N.y);
        c+=warm*.13*smoothstep(.728,.798,rim)*turn*sun;
        c+=vec3(.071,.059,.037)*smoothstep(.842,.905,rim)*base;
        if(mat>=21)c+=albedo*.024;
        c+=spec*warm*.36*smoothstep(.876,.94,max(dot(N,H),0.))*sun;
    }else{
        float skyBounce=.5+.5*N.y;
        vec3 ambient=mix(vec3(.403,.455,.572),vec3(.76,.836,.874),skyBounce);
        ambient*=mix(vec3(1.),vec3(.516,.619,.787),night);
        c=albedo*(ambient+warm*sun*(.262*turn+.255*direct));
        c+=spec*.73*pow(max(dot(N,H),0.),shine)*warm*sun;
    }
    if(mat==5||mat==10) c+=albedo*vec3(.216,.186,.066)*sun*max(0.,-dot(N,L)+.31);
    if(mat==4){
        vec2 uv=gl_FragCoord.xy/surface.yz;
        uv.y=1.-uv.y;
        vec2 ripple=N.xz*(.036+.05*rim)+vec2(grit-.5,pores-.5)*.003;
        vec3 mirror=texture(texture1,uv+ripple).rgb;
        c=mix(c*vec3(.61,.72,.76),mirror,.36+.5*pow(rim,1.4));
        c+=vec3(.061,.094,.075)*visible;
        c+=warm*.68*pow(max(dot(N,normalize(V+normalize(vec3(-.33,.23,-1.)))),0.),148.);
    }
    if(mat==16){
        vec2 current=abs(N.y)>.88 ? vec2(p.z,p.x-t*1.53) : vec2(p.x+.051*p.z,p.y+t*2.65);
        float swash=noise(current*vec2(6.,1.7));
        float rush=noise(current*vec2(22.,3.)+.76*swash);
        float bubbles=noise(current*vec2(70.,18.)+swash*1.54);
        c=mix(c*vec3(.64,.89,1.03),vec3(.72,.89,.86),rush*.54+swash*.16);
        c+=vec3(.255,.286,.231)*smoothstep(.56,.92,rush*.31+bubbles*.69);
    }
    if(mat==11)c=mix(c,vec3(.76,.94,.91),.19+.69*noise(p.xz*vec2(47.,5.)+p.y*3.+t*3.));
    if(mat==6)c=albedo*1.6;
    vec3 b=lantern.xyz-p;
    c+=albedo*vec3(1.,.527,.22)*lantern.w*(.18+.715*max(dot(N,normalize(b)),0.))/(.23+dot(b,b));
    if(mat>=21){
        c+=albedo*vec3(.048,.031,.005)*smoothstep(.44,.46,incidence);
        c=mix(c,c*vec3(.77,.808,.891),smoothstep(.73,.89,pattern)*.48);
        c+=warm*pow(rim,3.)*max(incidence,0.)*.18;
    }
    if(surface.x> -50. && mat!=4 && mat!=6 && mat!=11){
        // Short moving caustics at the waterline, attenuated up the bank.
        vec2 q=vec2(p.x+p.z*.44,p.y)*vec2(6.7,12.4);
        float caustic=noise(q+vec2(t*.63,.5*sin(p.x*4.2+t*1.6)));
        float falloff=1.-smoothstep(.05,1.12,p.y-surface.x);
        c+=vec3(.085,.193,.184)*falloff*(.16+.61*smoothstep(.39,.64,caustic));
    }
    float haze=max(0.,depth-eyeFocus.w*.9-.7);
    float mist=1.-exp(-.063*haze*(.78+(1.-smoothstep(-2.,1.6,p.y))*.27));
    vec3 veil=mix(fog,vec3(.671,.863,.874),.48*(1.-night));
    fog=mix(veil,fog,smoothstep(.75,1.,toSun));
    c+=vec3(1.,.68,.26)*pow(toSun,28.)*(.12+.33*mist)*(1.-night);
    c+=vec3(1.,.62,.26)*.048*sun*max(0.,dot(-V,L));
    c=mix(c,fog*.96,mist*.94);
    // Shoulder for the specular reflections that sweep across the glaze.
    vec3 high=max(vec3(0.),c-.74);
    c=min(c,vec3(.74))+.28*(1.-exp(-high*3.56));
    finalColor=vec4(c,eyeFocus.w/(eyeFocus.w+depth));
}
