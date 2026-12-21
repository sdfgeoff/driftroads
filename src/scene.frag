#version 330 core
in vec3 rgb;
in vec3 world;
in vec2 uv;
in vec3 normalWS;
in vec4 tangentWS;
in vec2 tc;
in vec3 glow;
flat in vec2 material;
uniform sampler2D albedoMap, normalMap, surfaceMap, aoMap, emissiveMap;
uniform vec4 driver;
uniform vec2 signals;
uniform float lamps;
const vec3 team[4]=vec3[4](vec3(.03,.92,1.),vec3(1.,.014,.23),vec3(1.,.58,.02),vec3(.33,1.,.12));
uniform int cabin;
uniform int finish;
uniform int studio;
uniform mat4 inverseCamera;
uniform vec3 centre;
vec3 softboxes(vec3 r,float rough){
 float blur=.018+rough*.24;
 float overhead=smoothstep(.42-blur,.42+blur,r.y)*(.42+.48*r.y);
 float strip=1.-smoothstep(.028,.029+blur,abs(r.y-.31+.11*r.x));
 float edge=1.-smoothstep(.015,.02+blur,abs(r.y-.62-.28*r.z));
 float lower=exp(-abs(r.y+.2)*9.);
 float rim=smoothstep(.63,.96,-r.x);
 return vec3(.067,.079,.16)+vec3(.66,.77,1.1)*overhead+
  (vec3(2.35,2.6,3.2)*strip+vec3(1.2,1.35,1.65)*edge)*(1.-rough*.68)
  +vec3(.05,.18,.42)*lower+rim*vec3(.25,.14,.22);
}
out vec4 frag;
uniform vec4 screen;
uniform int mode;
uniform sampler2D tex;
uniform samplerCube probe;
uniform vec3 eye;
uniform vec4 racers[4];
uniform float rush;
uniform mat3 localCar[4];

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
 vec3 haze=vec3(.24,.055,.38);
 vec3 c=rgb;
 float alpha=1.;
 if(mode==9){
    vec4 ray=inverseCamera*vec4(p*2.-1.,.9,1.);
    vec3 dir=normalize(ray.xyz/ray.w-eye);
    vec2 floorPos=eye.xz-centre.xz+dir.xz*(eye.y/max(-dir.y,.0001));
    float dist=length(floorPos*vec2(.84,.45));
    float pool=exp(-dist*dist*.088);
    float shadow=exp(-dist*dist*.75);
    float rim=exp(-abs(dir.y+.025)*5.);
    float light=exp(-length((p-vec2(.72,.61))*vec2(2.,2.6)));
    c=vec3(.022,.029,.063)+vec3(.15,.2,.31)*rim+vec3(.28,.39,.55)*light;
    vec3 deck=vec3(.053,.069,.12)+vec3(.22,.26,.33)*pool-vec3(.24,.265,.29)*shadow;
    deck+=vec3(.0,.16,.22)*exp(-abs(dist-1.)*5.);
    float lanes=abs(floorPos.x);
    float glow=exp(-pow(abs(lanes-.85)/.65,2.)-pow(abs(floorPos.y-4.7)/2.7,2.));
    deck+=vec3(.34,.42,.54)*glow*smoothstep(.52,1.,lamps);
    float grain=fract(sin(dot(floor(floorPos*160.),vec2(12.9,78.2)))*43758.54);
    deck+=grain*.016;
    c=mix(c,deck,smoothstep(.015,.27,-dir.y));
    c+=textureLod(tex,p,3.3).rgb*.32;
 }
 if(mode==0){
    vec4 ray=inverseCamera*vec4(p*2.-1.,.8,1.);
    vec3 dir=normalize(ray.xyz/ray.w-eye);
    float r=distance(dir,normalize(vec3(.08,-.018,1.)));
    c=mix(vec3(.012,.008,.065),haze,exp(-abs(dir.y)*4.4));
    c+=vec3(.96,.19,.26)*exp(-r*8.);
    if(r<.137 && (dir.y>-.018 || fract(dir.y*70.)>.29)) c=mix(vec3(1,.09,.34),vec3(1,.94,.55),smoothstep(-.153,.117,dir.y));
    if(dir.y<-.15)c*=.24;
    if(dir.y>.08 && r>.14 && fract(sin(dot(floor(dir*480.),vec3(12.9898,78.233,45.32)))*43758.54)>.998)c+=.45;
 }
 if(mode==1){
 if(uv.x>0.5 && rgb.r<.2){
 float grain=fract(sin(dot(floor(world.xz*vec2(7,60)),vec2(74.1,43.7)))*417.4);
 float gloss=exp(-abs(p.x-.57)*12.)*(.4+.6*grain);
 c+=vec3(.33,.063,.086)*gloss+vec3(.01,.02,.048)*grain;
 for(int i=0;i<4;i++){
 if(racers[i].y < -900.)continue;
 vec3 d=localCar[i]*(world-racers[i].xyz);
 float forward=d.z;
 float beam=abs(d.x);
 float spread=0.47+0.15*max(forward,0.);
 float falloff=exp(-max(forward,0.)*.062-abs(d.y)*.33);
 c+=vec3(.57,.66,.73)*smoothstep(.5,1.,lamps)
   *smoothstep(2.,4.,forward)*exp(-pow(abs(beam-.619)/spread,2.))*falloff;
 float light=exp(-abs(d.x)*1.1-abs(d.z+.7)*.54-abs(d.y));
 c+=light*team[i];
 }
 }else if(world.y>1. && rgb.r<.15){
 c+=vec3(.08,.02,.12)*exp(-abs(world.y)*.055);
 }
 c=mix(c,haze,smoothstep(30.,265.,1./gl_FragCoord.w));
 }
 if(mode==2){
 if(uv.x < -5.5){alpha=1.-smoothstep(.18,1.,uv.x+7.)*.98;}else if(uv.x < -2.){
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
 if(mode==7 || mode==8){
 vec4 color=texture(albedoMap,tc);
 vec3 base=color.rgb*rgb;
 vec3 emit=glow*texture(emissiveMap,tc).rgb;
 int kind=int(material.x+.5);
 if(kind==8){
    if(finish==1)base=vec3(.82,.025,.09);
    if(finish==2)base=vec3(.43,.76,.99);
    if(finish==3)base=vec3(.98,.34,.015);
 }
 if(kind==1){
    // Keep the paint texture and flake pattern across finishes.
    if(finish==1)base=base.bgr*vec3(1.,.27,.74);
    if(finish==2)base=base.bbb*vec3(.49,.85,1.);
    if(finish==3)base=base.bbb*vec3(1.,.38,.022);
 }
 if(kind==2)emit*=smoothstep(.55,.95,driver.y);
 if(kind==3)emit*=mix(.42,1.85,signals.x);
 if(kind==4)emit=mix(team[int(driver.x)],vec3(1.,.51,.04),signals.y)*(.57+driver.z*3.);
 if(kind>=10){
    const int digits[10]=int[10](63,6,91,79,102,109,125,7,127,111);
    int index=kind-10;
    int digit=(int(driver.w)/(index<7?100:index<14?10:1))%10;
    bool lit=(digits[digit] & (1<<(index%7)))!=0;
    emit=lit?vec3(.16,2.1,2.8):vec3(.0,.015,.025);
 }
 if(mode==8){frag=vec4(pow(base+emit,vec3(1./2.2)),1.);return;}
 vec3 n=normalize(normalWS);
 vec3 v=normalize(eye-world);
 vec3 tn=texture(normalMap,tc).xyz*2.-1.;
 if(abs(tangentWS.w)>.5){
    vec3 t=normalize(tangentWS.xyz-n*dot(n,tangentWS.xyz));
    n=normalize(mat3(t,cross(n,t)*tangentWS.w,n)*tn);
 }
 if(dot(n,v)<0.)n=-n;
 bool glass=kind==6;
 vec3 orm=texture(surfaceMap,tc).rgb;
 float ao=texture(aoMap,tc).r;
 float rough=clamp(uv.x*orm.g,.075,1.);
 float metal=uv.y*orm.b;
 vec3 f0=mix(vec3(.04),base,metal);
 vec3 r=reflect(-v,n);
 vec4 reflected=textureLod(probe,r,rough*5.);
 vec3 env=environment(r,rough)*(1.-.87*reflected.a)
          +reflected.rgb*(.65+3.5*reflected.rgb);
 if(studio==1)env=softboxes(r,rough);
 vec3 F=fresnel(f0,dot(n,v));
 vec3 linear=(base*(.24+.44*max(n.y,0.))*(1.-metal)+env*F*(1.-rough*.63))*ao;
 linear+=vec3(2.,1.48,1.7)*direct(n,v,normalize(vec3(.52,.78,.24)),base,f0,rough,metal);
 linear+=vec3(.44,.92,1.8)*direct(n,v,normalize(vec3(-.8,.45,-.3)),base,f0,rough,metal);
 if(kind==1){
    float stripe=exp(-abs(r.y-.42-.13*r.x)*27.);
    linear+=env*fresnel(vec3(.04),dot(n,v))*.42+stripe*vec3(.27,.35,.55);
 }
 if(glass){
    alpha=cabin==1?.06:min(.96,material.y*color.a+.64*F.r);
    linear+=env*F*.6;
 }
 linear+=emit;
 c=pow(linear/(1.+linear),vec3(1./2.2));
 }
 if(mode==4){
 float edge=abs(uv.x);
 float t=uv.y;
 alpha=pow(max(0.,1.-t),1.85)*exp(-edge*edge*3.4);
 c=rgb*.74+vec3(.37)*max(rgb.r,max(rgb.g,rgb.b))*exp(-edge*edge*24.-t*10.);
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
 if(studio==1)c=(c+bloom*.033)*(1.035-.38*dot(d,d));
 else c=(c+bloom*.067)*(1.08-.59*dot(d,d));
 }
 frag=vec4(c,alpha);
}
