#version 330 core
in vec3 rgb;
in vec3 world;
in vec2 uv;
out vec4 frag;
uniform vec4 screen;
uniform int mode;
uniform sampler2D tex;
uniform samplerCube probe;
uniform vec3 eye;
uniform vec3 racers[2];
uniform float rush;
uniform float tilt;

// Analytic night skyline in linear colour. Broaden the light strips for
// rough finishes rather than sampling a fixed sky colour.
vec3 environment(vec3 r,float rough){
 float a=atan(r.x,r.z);
 float y=r.y;
 vec3 sky=mix(vec3(.05,.023,.17),vec3(.58,.09,.32),exp(-abs(y)*5.));
 float tower=.12+.24*fract(sin(floor(a*8.))*42.);
 float edge=.012+rough*.18;
 sky*=.25+.75*smoothstep(tower-edge,tower+edge,y);
 vec3 strip=mix(vec3(.01,1.4,2.8),vec3(2.8,.022,.43),smoothstep(-.4,.4,r.x));
 sky+=strip*exp(-abs(y+.10)*2./edge)*(.8-rough*.56);
 sky+=vec3(.66,.8,1.25)*exp(-abs(y-.45-.2*r.x)*1.4/edge);
 sky+=vec3(4.,1.8,.55)*pow(max(0.,dot(r,normalize(vec3(.15,.24,1.)))),75.);
 return sky;
}
vec3 fresnel(vec3 f0,float cosine){
 return f0+(1.-f0)*pow(1.-clamp(cosine,0.,1.),5.);
}
vec3 direct(vec3 n,vec3 v,vec3 l,vec3 base,vec3 f0,float rough,float metal){
 vec3 h=normalize(l+v);
 float nl=max(dot(n,l),0.);
 float nv=max(dot(n,v),.001);
 float nh=max(dot(n,h),0.);
 float a=rough*rough;
 float d=nh*nh*(a*a-1.)+1.;
 float D=a*a/(3.14159*d*d);
 float k=(rough+1.)*(rough+1.)*.125;
 float vis=.25/((nl*(1.-k)+k)*(nv*(1.-k)+k));
 vec3 F=fresnel(f0,dot(h,v));
 return nl*((1.-F)*(1.-metal)*base/3.14159+F*D*vis);
}
void main(){
 vec2 p=(gl_FragCoord.xy-screen.xy)/screen.zw;
 vec2 q=(p-vec2(.57,.59+tilt))*vec2(screen.z/screen.w,1);
 float r=length(q);
 vec3 haze=vec3(.24,.055,.38);
 vec3 c=rgb;
 float alpha=1.;
 if(mode==0){
 c=mix(vec3(.012,.008,.065),haze,exp(-abs(p.y-.39)*6.));
 c+=vec3(.96,.19,.26)*exp(-r*8.);
 if(r<.137 && (q.y>0. || fract(q.y*70.)>.29)) c=mix(vec3(1,.09,.34),vec3(1,.94,.55),smoothstep(-.135,.135,q.y));
 if(p.y<.38+tilt)c*=.24;
 if(p.y>.5 && r>.14 && fract(sin(dot(floor(gl_FragCoord.xy),vec2(12.9898,78.233)))*43758.54)>.998)c+=.45;
 }
 if(mode==1){
 if(abs(world.y)<.035 && rgb.r<.2){
 float grain=fract(sin(dot(floor(world.xz*vec2(7,60)),vec2(74.1,43.7)))*417.4);
 float gloss=exp(-abs(p.x-.57)*12.)*(.4+.6*grain);
 c+=vec3(.33,.063,.086)*gloss+vec3(.01,.02,.048)*grain;
 for(int i=0;i<2;i++){
 vec3 d=world-racers[i];
 float light=exp(-abs(d.x)*1.1-abs(d.z+.7)*.54-abs(d.y));
 c+=light*(i==0?vec3(.0,.78,1.):vec3(1.,.028,.26));
 }
 }else if(world.y>1. && rgb.r<.15){
 c+=vec3(.08,.02,.12)*exp(-abs(world.y)*.055);
 }
 c=mix(c,haze,smoothstep(30.,265.,1./gl_FragCoord.w));
 }
 if(mode==2){
 if(uv.x < -2.){
    vec2 d=uv+vec2(4.,0.);
    float radius=length(d);
    float angle=atan(d.x,-d.y);
    float index=(angle/2.04+1.)*25.;
    float nearest=clamp(round(index),0.,50.);
    float major=1.-step(.5,mod(nearest,5.));
    float tick=max(abs(index-nearest)*.071-.010,abs(radius-(.85-major*.032))-.034-major*.032);
    float aa=max(fwidth(radius),.006);
    float shape=1.-smoothstep(-aa*.5,aa*.5,tick);
    float charge=rgb.r*50.;
    float lit=step(nearest,charge)*step(.01,charge);
    float tip=step(abs(nearest-charge),.5)*lit;
    vec3 red=mix(vec3(.39,.042,.05),vec3(1.,.104,.095),lit);
    c=vec3(.024,.012,.052)+red*.41*exp(-max(tick,0.)*37.);
    c=mix(c,mix(red,vec3(1.),tip),shape);
    alpha=(1.-smoothstep(.78,1.,radius))*(1.-smoothstep(.44,.60,d.y))*.88;
    alpha=max(alpha,shape);
 }else alpha=uv.x<0. ? .88 : texture(tex,uv).r;
 }
 if(mode==3){
 vec3 n=normalize(cross(dFdx(world),dFdy(world)));
 vec3 v=normalize(eye-world);
 bool glass=uv.x>2.;
 if(glass){
    vec2 f=uv-vec2(5.,0.);
    n=vec3(2.*f.x,1.-dot(f,f),2.*f.y)/(1.+dot(f,f));
 }
 if(dot(n,v)<0.) n=-n;
 float rough=glass?.1:clamp(uv.x,.08,1.);
 float metal=glass?0.:uv.y;
 vec3 base=pow(rgb,vec3(2.2));
 vec3 f0=mix(vec3(.04),base,metal);
 vec3 r=reflect(-v,n);
 // The capture contains the actual scene, with mip levels for rough paint.
 vec4 reflected=textureLod(probe,r,rough*5.);
 vec3 env=environment(r,rough)*(1.-.87*reflected.a)
          +reflected.rgb*(.65+3.5*reflected.rgb);
 vec3 F=fresnel(f0,dot(n,v));
 vec3 linear=base*(.19+.32*max(n.y,0.))*(1.-metal)+env*F*(1.-rough*.63);
 linear+=vec3(2.,1.48,1.7)*direct(n,v,normalize(vec3(.52,.78,.24)),base,f0,rough,metal);
 linear+=vec3(.44,.92,1.8)*direct(n,v,normalize(vec3(-.8,.45,-.3)),base,f0,rough,metal);
 if(!glass && metal>.5)linear+=env*fresnel(vec3(.04),dot(n,v))*.36;
 c=uv.x<0.?rgb:pow(linear/(1.+linear),vec3(1./2.2));
 }
 if(mode==4){
 float edge=abs(uv.x);
 float t=uv.y;
 alpha=pow(max(0.,1.-t),1.85)*exp(-edge*edge*3.4);
 c=rgb+vec3(.72)*max(rgb.r,max(rgb.g,rgb.b))*exp(-edge*edge*24.-t*10.);
 }
 if(mode==5){
 vec2 d=p-.5;
 vec2 offset=d*dot(d,d)*rush*.044;
 c=texture(tex,p).rgb;
 for(int i=1;i<=4;i++)c+=texture(tex,p-offset*(float(i)/4.)).rgb;
 c*=.2;
 vec3 bloom=vec3(0.);
 for(int i=0;i<8;i++){
 float a=float(i)*.785398;
 vec2 u=vec2(cos(a),sin(a))/screen.zw;
 bloom+=max(vec3(0.),textureLod(tex,p+u*4.,2.).rgb-.32);
 bloom+=max(vec3(0.),textureLod(tex,p+u*13.,4.).rgb-.15)*.62;
 }
 c=(c+bloom*.108)*(1.08-.59*dot(d,d));
 }
 frag=vec4(c,alpha);
}
