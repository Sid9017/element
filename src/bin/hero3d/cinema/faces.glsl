// Ink applied in each head's own coordinates. Eyelids compress along the
// curved cheek. Perspective interpolation and depth testing handle profiles.
in vec3 faceUV;
uniform vec4 expression;

float mark(float d) {
    float w=max(.0007,fwidth(d)*.61);
    return 1.-smoothstep(-w,w,d);
}
float ellipse(vec2 q,vec2 radii){return mark(length(q/radii)-1.);}
float dash(vec2 q,vec2 a,vec2 b,float width) {
    vec2 v=b-a;
    float f=clamp(dot(q-a,v)/dot(v,v),0.,1.);
    return mark(length(q-a-v*f)-width);
}
vec3 facePaint(vec3 c,int id,float t){
    bool keeper=id==21;
    bool sprout=id==22;
    bool puff=id==23;
    bool bear=id==24;
    bool elder=id==25;
    vec2 p=faceUV.xy;
    float f=faceUV.z;
    float x=abs(p.x);
    vec2 side=vec2(x,p.y);
    vec3 dark=vec3(.078,.122,.155);
    vec3 cream=vec3(1.,.887,.626);
    vec3 lip=vec3(.353,.193,.124);
    float happy=keeper?expression.y:1.;
    float open=keeper?expression.x:smoothstep(.018,.114,abs(mod(t+.318*float(id),3.77)-2.23));
    float surprise=sprout?smoothstep(12.,13.67,t)*(1.-smoothstep(18.83,20.,t)):0.;
    if(keeper){
        c=vec3(.384,.695,.556);
        float chin=mark(p.y+.171+.024*cos(x*9.6));
        c=mix(c,cream,chin);
        float crown=ellipse(p-vec2(-.05,.961),vec2(.743,.251));
        c=mix(c,vec3(.543,.754,.453),crown);
        float stripe=dash(side,vec2(.67,.165),vec2(.926,.273),.036);
        c=mix(c,vec3(.153,.403,.346),stripe);

        float fork=dash(side,vec2(.013,.527),vec2(.247,.799),.017);
        float jewel=mark(x+abs(p.y-.493)-.095);
        c=mix(c,vec3(1.,.816,.403),f*max(fork,jewel));
        c=mix(c,vec3(.96,.764,.426),f*max(ellipse(side-vec2(.79,-.01),vec2(.029,.035)),
             ellipse(side-vec2(.687,.039),vec2(.036,.038))));
        c=mix(c,vec3(.424,.282,.188),f*ellipse(side-vec2(.094,-.185),vec2(.026,.024)));
    }else if(bear){
        c=mix(vec3(.819,.36,.141),cream,ellipse(vec2(x,p.y+.128+.107*cos(x*5.)),vec2(.737,.694))*f);
        c=mix(c,dark,ellipse(p-vec2(0.,-.134),vec2(.114,.073))*f);
    }else if(puff){
        c=mix(vec3(.998,.976,.861),vec3(.994,.866,.676),ellipse(p-vec2(0.,-.02),vec2(.632,.69))*f);
    }else if(elder){
        c=mix(vec3(.917,.596,.337),vec3(.933,.907,.826),mark(p.y+.261-.102*x));
    }else{
        c=mix(cream,vec3(1.,.953,.759),ellipse(p-vec2(-.41,.639),vec2(.159,.058))*f*.83);
    }
    float spacing=keeper?.412:bear?.305:.342;
    float brows=keeper?.414:.36;
    float blush=ellipse(side-vec2(keeper?.66:.584,keeper?-.161:-.144),vec2(.118,.047));
    if(!elder)c=mix(c,vec3(.983,.493,.341),.84*blush*f);
    vec2 brow=side-vec2(spacing,brows);
    float arch=abs(brow.y-.03+1.62*brow.x*brow.x-.18*(1.-happy)*brow.x);
    c=mix(c,keeper?vec3(.219,.354,.247):vec3(.461,.252,.155),
        f*mark(arch-.024)*mark(abs(brow.x)-.136));
    if(keeper)c=mix(c,vec3(.986,.789,.378),f*mark(abs(brow.y-.061+1.62*brow.x*brow.x)-.012)*mark(abs(brow.x)-.109));
    vec2 q=side-vec2(spacing,keeper?.076:.057);
    vec2 radius=vec2(keeper?.161:bear?.12:.148,(keeper?.212:.211)*(.067+.933*open)*(1.+surprise*.13));
    q.y-=.018*(1.-open);
    float mask=ellipse(q,radius);
    vec2 iris=vec2(q.x*sign(p.x)-.019*sin(t*2.09),q.y-.004);
    vec3 eye=mix(vec3(1.,.981,.9),vec3(.578,.264,.084),ellipse(iris,vec2(radius.x*.871,.203)));
    eye=mix(eye,vec3(.076,.085,.132),ellipse(iris-vec2(0.,.019),vec2(radius.x*.764,.172)));
    eye=mix(eye,vec3(1.,.986,.877),max(ellipse(iris-vec2(-.047,.074),vec2(.043,.049)),
          ellipse(iris-vec2(.049,-.056),vec2(.021,.019))));
    float closeLid=mark(length(vec2(max(abs(q.x)-.139,0.),q.y+.013-.047*pow(min(1.,abs(q.x)/.139),2.)))-.016);
    c=mix(c,dark,f*mix(closeLid,ellipse(q,radius+.017),smoothstep(.081,.29,open)));
    c=mix(c,eye,f*mask*smoothstep(.09,.32,open));
    float span=keeper?.193:.093;
    float v=clamp(x/span,0.,1.);
    float line=p.y+(keeper?.344:.242)-(.022+.04*happy)*v*v;
    float smile=mark(length(vec2(max(x-span,0.),line))-.018);
    c=mix(c,lip,smile*f);
    if(keeper){
        float laugh=ellipse(p-vec2(0.,-.340),vec2(.158,.061))*mark(line);
        c=mix(c,mix(vec3(.918,.492,.409),lip,step(-.363,p.y)),f*laugh*smoothstep(.611,.836,happy));
    }
    if(sprout)c=mix(c,lip,surprise*f*ellipse(p-vec2(0.,-.215),vec2(.065,.087)));
    return c;
}
