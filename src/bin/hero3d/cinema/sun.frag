out vec4 finalColor;
void main(){
    float z=gl_FragCoord.z*255.;
    finalColor=vec4(floor(z)/255.,fract(z),0.,1.);
}
