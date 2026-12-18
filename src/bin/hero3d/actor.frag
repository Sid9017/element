// Soft ink, translucent water, cloud, fire and baked stone share the same face.
in float distanceToEye;
uniform vec4 filmView;
in vec3 local;
in vec3 normal;
in vec3 shell;
uniform vec4 sizeAlpha;
uniform vec4 motion;
uniform vec4 forms;
uniform vec4 face; // yaw, pitch, blink, morph
uniform vec4 positionTime;
out vec4 finalColor;

float band(float edge, float v) {
    float w = max(.001, fwidth(v)*.65);
    return smoothstep(edge-w, edge+w, v);
}
void main() {
    if(sizeAlpha.z>.5){
        float z=gl_FragCoord.z*255.;
        finalColor=vec4(floor(z)/255.,fract(z),0.,1.);
        return;
    }
    vec3 n = normalize(normal);
    vec3 d = normalize(local);
    vec3 V = normalize(filmView.w>0. ? filmView.xyz : vec3(0.,15.,13.2));
    vec3 L = normalize(vec3(-.55,.81,-.24));
    vec3 H = normalize(L+V);
    float t = positionTime.w;
    float ndl = dot(n,L);
    float view = clamp(dot(n,V),0.,1.);
    float rim = pow(1.-view,2.3);
    float top = smoothstep(.34,.99,ndl);
    float base = smoothstep(-.55,.05,-d.y);
    float h = max(0.,dot(n,H));
    // Project the face onto the visible skin. The centre follows the squash
    // spring, but high-frequency ripples and flame tips do not stretch the eyes.
    float cy = .76*((.90-.19*forms.x-.10*forms.y-.04*forms.w)*(1.+motion.z)
                     -.16*(1.-forms.w)*(1.-smoothstep(0.,.24,motion.w))
                     +forms.y*(.24+.095*sin(4.2*t)));
    vec3 across=normalize(cross(vec3(0.,1.,0.),V));
    vec2 screen = vec2(dot(shell,across),dot(shell-vec3(0.,cy,0.),cross(V,across)));
    float a = face.x;
    vec2 gaze = vec2(.53*sin(a),.46*sin(face.y)-.045+.07*forms.w);
    vec2 uv = screen-gaze;
    uv.y -= uv.x*(.12*a+.04*motion.x);
    uv.x = abs(uv.x) - .236*cos(a*.86);
    float smile = .022 - .88*abs(uv.x);
    float eye = length(vec2(uv.x/(.101*cos(a*.64)), (uv.y-face.z*smile)/mix(.196+motion.z*.15,.025,face.z)));
    float shine = (.22*pow(h,20.)+.26*band(.971,h)+.41*band(.991,h))*smoothstep(1.4,2.7,eye);

    // Soft ink absorbs the key light. Only water has a specular lobe.
    vec3 ink = mix(vec3(.022,.024,.047),vec3(.068,.075,.124),smoothstep(-.16,.8,ndl));
    ink += top*vec3(.048,.052,.066) + .012*base*vec3(1.,.35,1.);
    ink += vec3(.049,.066,.087)*rim + vec3(.034,.036,.032)*max(0.,-n.y);
    ink *= .86+.14*smoothstep(.0,.12,view);

    vec3 water = mix(vec3(.025,.29,.70),vec3(.09,.76,.99),smoothstep(.0,.84,ndl));
    water += vec3(.06,.56,.44)*smoothstep(.1,.72,-n.y) + .35*rim;
    water += vec3(.38,.68,.82)*band(.54,rim)+.71*shine;
    water += .24*band(.7,sin(d.x*11.+t*4.+d.z*7.)*sin(d.y*14.+t))*smoothstep(.15,.65,-d.y);

    vec3 wind = mix(vec3(.29,.74,.74),vec3(.84,.96,.89),smoothstep(-.4,.8,ndl));
    wind += vec3(.065,.05,.04)*band(.44,ndl)+rim*.2;

    float center = 1.-length(vec2(screen.x*1.5, (screen.y+.19)*1.32)) + .095*sin(12.*d.x-5.*t+d.z*9.);
    vec3 fire = mix(vec3(.98,.15,.035),vec3(1.,.54,.045),smoothstep(.08,.42,center));
    fire = mix(fire,vec3(1.,.84,.25),smoothstep(.39,.76,center));
    fire += rim*vec3(1.,.55,.06);

    vec3 stone = mix(vec3(.31,.145,.13),vec3(.84,.48,.23),.26*ndl+.46*band(.25,ndl)+.22);
    stone += vec3(.18,.21,.12)*band(.66,ndl);
    float seam = abs(sin(d.x*5. + d.y*3.+.36*sin(d.z*20.))+.4*sin(d.z*13.));
    stone += vec3(.48,.52,.17)*(1.0-band(.052,seam))*smoothstep(.55,.87,abs(d.x));

    vec3 body = ink * max(0.,1.-dot(forms,vec4(1.))) + forms.x*water + forms.y*wind + forms.z*fire + forms.w*stone;
    body = mix(body, vec3(1.,.95,.68), face.w*rim);
    float mask = smoothstep(.1,.3,dot(d,V));
    vec3 white = mix(vec3(1.,.995,.96),vec3(.063,.103,.18),forms.y);
    body = mix(body,body*.58,mask*(1.-band(1.10,eye))*.58);
    body = mix(body,white,mask*(1.-band(1.,eye)));
    if (filmView.w>0.) {
        vec3 cel=mix(vec3(.039,.052,.099),vec3(.089,.093,.157),smoothstep(-.214,-.174,ndl));
        cel+=vec3(.078,.096,.117)*smoothstep(.54,.583,ndl);
        cel+=vec3(.061,.075,.099)*smoothstep(.72,.79,rim)*top;
        // The film rig turns in world space. Even a reflected camera sees
        // the same side of the face and the same gaze on the surface.
        vec3 forward=vec3(sin(a)*cos(face.y),sin(face.y),cos(a)*cos(face.y));
        vec3 tangent=vec3(cos(a),0.,-sin(a));
        vec2 paint=vec2(dot(d,tangent),dot(d,cross(forward,tangent)));
        paint.x=abs(paint.x)-.29;
        float arc=.035-.82*abs(paint.x);
        float inkEye=length(vec2(paint.x/.123,(paint.y-face.z*arc)/mix(.266,.035,face.z)));
        body=mix(cel,white,smoothstep(.05,.2,dot(d,forward))*(1.-band(1.,inkEye)));
        finalColor = vec4(body,filmView.w/(filmView.w+distanceToEye));
    } else finalColor = vec4(body,sizeAlpha.y);
}
