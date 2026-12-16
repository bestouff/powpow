(()=>{
'use strict';
const {sin,cos,abs,pow,min,max,floor,exp}=Math;
const noise=(i,j=0)=>{const a=sin(i*13.139+j*79.3456)*43334.315;return a-floor(a)};
const mix=(x,y,t)=>x+t*(y-x);
function field(x,y){
 let a=floor(x),b=floor(y),u=x-a,v=y-b;
 u=u*u*(3-2*u);v=v*v*(3-2*v);
 return mix(mix(noise(a,b),noise(a+1,b),u),mix(noise(a,b+1),noise(a+1,b+1),u),v);
}
// Flocons en volume autour de la caméra. Le champ se recycle au-delà de son frustum.
function precipitation(T,scene,high){
 const count=high?2400:1140,xyz=new Float32Array(count*3),sizes=new Float32Array(count);
 for(let i=0;i<count;i++){
  xyz[i*3]=noise(i,5)*115-57.5;
  xyz[i*3+1]=noise(i,17)*68-26;
  xyz[i*3+2]=-noise(i,27)*143+10;
  sizes[i]=.071+.19*noise(i,21)**2;
 }
 const g=new T.BufferGeometry();
 g.setAttribute('position',new T.BufferAttribute(xyz,3).setUsage(T.DynamicDrawUsage));
 g.setAttribute('flakeSize',new T.BufferAttribute(sizes,1));
 const uniforms={weatherStrength:{value:0},weatherWind:{value:0},focal:{value:650}};
 const mat=new T.ShaderMaterial({
  uniforms,depthWrite:false,transparent:true,
  vertexShader:`attribute float flakeSize;
   uniform float focal,weatherWind;
   varying float opacity,randomPhase;
   void main(){
    vec4 p=modelViewMatrix*vec4(position,1.);
    gl_Position=projectionMatrix*p;
    gl_PointSize=clamp(flakeSize*focal*(1.+weatherWind*.09)/max(1.,-p.z),1.,46.);
    opacity=smoothstep(.65,2.4,-p.z)*(1.-smoothstep(27.,112.,-p.z));
    randomPhase=fract(flakeSize*87.);
   }`,
  fragmentShader:`uniform float weatherStrength,weatherWind;
   varying float opacity,randomPhase;
   void main(){
    vec2 p=gl_PointCoord*2.-1.;
    float angle=.07+weatherWind*.061;
    p=mat2(cos(angle),sin(angle),-sin(angle),cos(angle))*p;
    p.x*=1.+weatherWind*.26;
    float distanceFromCenter=length(p);
    float a=(1.-smoothstep(.04,.96,distanceFromCenter))*opacity*weatherStrength;
    gl_FragColor=vec4(.91,.957,1.,a*(.66+.23*randomPhase));
   }`
 });
 const particles=new T.Points(g,mat);
 particles.name='Flocons de Saint-Hilaire';
 particles.frustumCulled=false;
 particles.renderOrder=12;
 let wind=0,strength=0;
 const wrap=(v,min,size)=>v<min?v+size:v>min+size?v-size:v;
 scene.add(particles);
 return {
  setClimate(amount,gust){
   strength=amount;wind=gust;
   uniforms.weatherStrength.value=amount;
   uniforms.weatherWind.value=gust;
   particles.visible=amount>0;
  },
  update(cam,dt){
   if(!strength)return;
   uniforms.focal.value=720*cam.zoom;
   const dx=Math.abs(cam.position.x-particles.position.x)<15?cam.position.x-particles.position.x:0;
   const dy=Math.abs(cam.position.y-particles.position.y)<15?cam.position.y-particles.position.y:0;
   const dz=Math.abs(cam.position.z-particles.position.z)<15?cam.position.z-particles.position.z:0;
   particles.position.copy(cam.position);
   for(let i=0;i<count;i++){
    const j=i*3;
    xyz[j]=wrap(xyz[j]+(wind+sizes[i]*16)*dt-dx,-57.5,115);
    xyz[j+1]=wrap(xyz[j+1]-(.71+sizes[i]*18)*dt-dy,-26,68);
    xyz[j+2]=wrap(xyz[j+2]+(.8+wind*.78)*dt-dz,-133,143);
   }
   g.attributes.position.needsUpdate=true;
  }
 };
}
function alpine(T,scene,geo,images,high=true){
 const index=0;
 const sun=new T.Vector3();
 const fog=new T.FogExp2(0xb6cceb,.0021);
 scene.fog=fog;
 const grade=new T.Color();
 const mood={value:0}, airTime={value:0}, ambient={value:1}, wet={value:0},dawnBlend={value:0};
 const lampPosition=new T.Vector3(),lampAxis=new T.Vector3(), lampStrength={value:0};
 const lamp=new T.SpotLight(0xffecc9,0,68,.59,.79,1.4);
 scene.add(lamp,lamp.target);
 // Chacune des ambiances règle le ciel, l'éclairage local et la visibilité.
 const climates={
  day:    {n:0, sun:[.63,.66,.42], fog:0xb6d0ed,density:.00083, sky:0xf0f6ff, ground:0x9ab3dc, diffuse:1.55, rim:1.01, key:2.22, keyColor:0xfff0da, snowColor:0xe9f3ff, exposure:1.07, flakes:0, wind:0, lamp:0},
  sunset: {n:1, sun:[-.96,.21,.08],fog:0xc2aac9,density:.00104, sky:0xf5c9cc, ground:0x7d80b2, diffuse:1.31, rim:.87, key:1.97, keyColor:0xffb472, snowColor:0xf1c3c6, exposure:1.04, flakes:0, wind:0, lamp:0},
  night:  {n:2, sun:[.125,.247,-.961],  fog:0x293d66,density:.00143, sky:0x8db5ff, ground:0x647fb6, diffuse:.84, rim:.56, key:.79, keyColor:0xb0cbff, snowColor:0x83a6ec, exposure:.54, flakes:0, wind:0, lamp:1},
  snow:   {n:3, sun:[-.24,.75,-.53], fog:0xc3cfdd,density:.0042, sky:0xe5edfa, ground:0xb6c4d6, diffuse:1.8, rim:.48, key:.8, keyColor:0xc9d9f0, snowColor:0xe0eafa, exposure:.99, flakes:.74, wind:2.1, lamp:0},
  storm:  {n:4, sun:[.67,.43,-.32],  fog:0x8394ae,density:.0173, sky:0xc7d7e9, ground:0x7d94b6, diffuse:1.29, rim:.43, key:.53, keyColor:0xb6c3e0, snowColor:0xb9cbe1, exposure:.83, flakes:1, wind:8.7, lamp:.44}
 };
 let climate=climates.day;
 const hemi=new T.HemisphereLight(0xfffaff,0x92acdf,1.66);scene.add(hemi);
 const tone=new T.Color(),lightNext=new T.Vector3(),woodShades=new Set();
 const rim=new T.DirectionalLight(0xffefd7,1.02);rim.position.set(1,.5,1.6);scene.add(rim);
 const light=new T.DirectionalLight(0xffe0b2,2.01);scene.add(light,light.target);
 light.castShadow=true;light.shadow.mapSize.set(high?2048:1024,high?2048:1024);
 Object.assign(light.shadow.camera,{left:-52,right:52,top:52,bottom:-52,near:1,far:320});light.shadow.camera.updateProjectionMatrix();
 light.shadow.normalBias=.027;light.shadow.bias=-.00015;light.shadow.radius=2;
 function tex(name,srgb=false){
  const t=new T.Texture(images[name]);t.wrapS=t.wrapT=T.RepeatWrapping;t.anisotropy=high?8:2;
  t.colorSpace=srgb?T.SRGBColorSpace:T.NoColorSpace;t.needsUpdate=true;return t;
 }
 const skyTex=tex('horizon',true);skyTex.wrapS=T.MirroredRepeatWrapping;skyTex.wrapT=T.ClampToEdgeWrapping;
 const sky=new T.Mesh(new T.SphereGeometry(1600,48,32),new T.ShaderMaterial({
  uniforms:{azimuth:{value:[.03,-.28,.19,-.1,.13,-.245,-.065,.16,.265,-.179,.205,-.041][index]},photo:{value:skyTex},sun:{value:sun},mood,airTime,dawnBlend,airColor:{value:fog.color}},
  side:T.BackSide,depthWrite:false,toneMapped:false,
  vertexShader:`varying vec3 dir;
  void main(){dir=position;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
  fragmentShader:`varying vec3 dir;
  uniform sampler2D photo;
  uniform vec3 sun,airColor;
  uniform float mood,airTime,dawnBlend,azimuth;
  float hash(vec2 p){
   vec3 a=fract(vec3(p.xyx)*.1031);
   a+=dot(a,a.yzx+33.33);
   return fract((a.x+a.y)*a.z);
  }
  float clouds(vec2 p){
   vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f);
   return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
  }
  void main(){
   vec3 view=normalize(dir);float h=asin(clamp(view.y,-1.,1.));
   float az=atan(view.x,-view.z),r=distance(view,sun);
   vec2 st=vec2(.59+azimuth+.39*az,.523+1.01*h);
   vec3 alps=mix(airColor,texture2D(photo,st).rgb,.037);
   float luma=dot(alps,vec3(.21,.72,.07));
   vec2 q=vec2(az*5.,h*18.)+vec2(airTime*.014,0.);
   float n=.6*clouds(q)+.29*clouds(q*2.39)+.11*clouds(q*5.12);
   float cover=smoothstep(.57,.84,n);
   float dome=smoothstep(.085,.56,h);
   vec3 ink;
   if(mood<1.5){
    float gold=step(.5,mood)*(1.-dawnBlend);
    vec3 clearPeaks=mix(alps*.64+luma*.35,vec3(.63,.78,.92),.15)+vec3(.04,.081,.122);
    vec3 warmPeaks=alps*vec3(.79,.71,.88)+vec3(.034,.009,.025);
    vec3 blue=mix(vec3(.422,.693,.87),vec3(.026,.241,.545),dome);
    vec3 dusk=mix(vec3(.87,.41,.26),vec3(.038,.081,.244),dome);
    blue=mix(blue,vec3(.94,.97,.99),cover*.62*(1.-dome*.38));
    dusk=mix(dusk,vec3(.98,.49,.33),cover*(1.-dome*.76)*.8);
    ink=mix(mix(clearPeaks,warmPeaks,gold),mix(blue,dusk,gold),smoothstep(.09,.25+gold*.05,h));
    ink=mix(ink,airColor,(1.-smoothstep(-.61,-.21+gold*.06,h))*.83);
    ink+=mix(vec3(.36,.34,.263)*exp(-r*9.),vec3(.66,.27,.11)*exp(-r*5.8)+vec3(1.,.51,.19)*exp(-r*18.),gold);
    ink+=mix(vec3(2.,1.83,1.33),vec3(2.4,1.28,.65),gold)*(1.-smoothstep(.021+gold*.008,.026+gold*.007,r));
   }else if(mood<2.5){
    vec3 peaks=vec3(.008,.015,.04)+luma*vec3(.16,.27,.49)*.47;
    vec3 azure=mix(vec3(.041,.084,.173),vec3(.003,.008,.031),dome);
    ink=mix(peaks,azure,smoothstep(.104,.245,h));
    ink=mix(ink,airColor,(1.-smoothstep(-.6,-.15,h))*.82);
    vec2 stars=vec2(az,h)*189.;
    vec2 cell=floor(stars);
    float rand=hash(cell),size=.061+hash(cell+7.)*.115;
    vec2 offset=vec2(hash(cell+22.),hash(cell-19.))*.54-.27;
    float glint=(1.-smoothstep(size*.37,size,length(fract(stars)-.5+offset)));
    ink+=vec3(.69,.85,1.)*glint*step(.932,rand)*smoothstep(.13,.25,h)*(.66+rand)*smoothstep(.055,.105,r)*(1.-.52*cover);
    ink+=vec3(.084,.159,.315)*exp(-r*9.);
    float craters=clouds(vec2(az,h)*117.)*.31+.69;
    ink+=vec3(.69,.85,1.)*craters*(1.-smoothstep(.031,.034,r));
   }else{
    float storm=step(3.5,mood);
    vec3 wool=mix(airColor*1.17,airColor*(.72-.28*storm),dome);
    wool*=mix(.91,1.19,n);
    ink=mix(airColor,wool,smoothstep(-.31,.49,h));
    ink=mix(ink,alps*.66+airColor*.34,(1.-storm)*.55*smoothstep(-.39,-.08,h)*(1.-smoothstep(.07,.22,h)));
    ink+=vec3(.16,.173,.19)*exp(-r*4.9)*(1.-.82*storm);
   }
   gl_FragColor=vec4(ink,1.);
   #include <colorspace_fragment>
  }`
 }));sky.renderOrder=-10;sky.frustumCulled=false;scene.add(sky);
 const weatherSnow=precipitation(T,scene,high);
 function data(array,w,h){
  const t=new T.DataTexture(array,w,h,T.RedFormat);
  t.needsUpdate=true;t.magFilter=T.LinearFilter;t.minFilter=T.LinearMipmapLinearFilter;t.generateMipmaps=true;return t;
 }
 const maps={valley:tex('vallee',true),grit:tex('powder'),flakes:tex('snow'),rock:tex('granite'),grain:tex('ridge'),
   piste:data(geo.mask,1500,1250),bois:data(geo.canopy,1200,1000)};
 const mat=new T.MeshLambertMaterial();
 const overview={value:1};
 mat.onBeforeCompile=shader=>{
  const vars='varying vec3 P,N; varying float concavity;\n';
  shader.vertexShader=vars+'attribute float curve;\n'+shader.vertexShader.replace('#include <begin_vertex>',`#include <begin_vertex>
   P=position;N=normal;concavity=curve;`);
  for(const key of Object.keys(maps))shader.uniforms[key]={value:maps[key]};
  Object.assign(shader.uniforms,{mood,dir:{value:sun},overview});
  shader.fragmentShader=vars+`uniform float mood,overview;
    uniform sampler2D grit,flakes,rock,grain,bois,piste,valley;
    uniform vec3 dir;\n`+shader.fragmentShader.replace('#include <shadowmap_pars_fragment>', '#include <shadowmap_pars_fragment>\n#include <shadowmask_pars_fragment>').replace('#include <opaque_fragment>',`
   vec3 norm=normalize(N);
   vec2 st=(P.xz+3000.)/vec2(6000.,5000.);
   float nearVal=1.-smoothstep(.415,.5,max(abs(st.x-.5),abs(st.y-.5)));
   float track=texture2D(piste,st).r*nearVal;
   float dst=distance(cameraPosition,P);
   float relief=clamp(.5+concavity,-.1,1.);
   vec2 uv=vec2(P.x,P.z-.27*P.y);
   vec2 rv=vec2(.65*P.x+.69*P.z,P.y-.32*P.x+.23*P.z);
   float big=texture2D(rock,rv*.0034).r;
   float vein=texture2D(rock,vec2(.72*P.x-.71*P.z,P.y+.11*P.z)*.016).r;
   vec2 sand=texture2D(grit,uv*.137).xy*2.-1.;
   vec2 grains=texture2D(grit,uv*.027).xy*2.-1.;
   float dust=texture2D(flakes,uv*.0118+grains*.001).r;
   float slope=norm.y+.46*(big-.47)+.32*(vein-.43);
   float stone=(1.-smoothstep(.53,.775,slope))*(1.-track);
   float wood=texture2D(bois,st).r;
   float woods=mix((1.-smoothstep(1480.,1950.,P.y+104.*(big-.5)))*smoothstep(.72,.93,norm.y)*.65,smoothstep(.04,.31,wood),nearVal)*(1.-track);
   float ripples=dot(sand+grains*1.1,vec2(-.34,.83));
   float sparkle=dot(normalize(cameraPosition-P),reflect(-dir,norm));
   float sunLight=smoothstep(-.09,.86,dot(norm,dir));
   vec3 tint=mix(vec3(.172,.307,.555),vec3(.968,.945,.913),sunLight)*(.79+.19*relief+.25*(dust-.49));
   tint+=vec3(.12,.093,.055)*pow(max(0.,sparkle),15.);
   vec3 stoneColor=mix(vec3(.029,.049,.097),vec3(.333,.286,.247),sunLight)*(.53+.5*big+.6*vein);
   // Stratification du calcaire, nets ressauts autour du plateau.
   float strata=texture2D(rock,vec2(P.x*.018+P.z*.013,P.y*.119+.15*vein)).g;
   float seams=texture2D(grain,vec2((P.x*.81-P.z*.51)*.027,P.y*.005)).r;
   float cracks=smoothstep(.35,.76,seams*.58+vein*.35+strata*.23);
   stoneColor=mix(vec3(.085,.096,.117),vec3(.39,.335,.268),sunLight)*(.56+.48*big+.66*vein)*(.55+.65*cracks+.33*strata);
   tint=mix(tint,stoneColor,stone);
   tint=mix(tint,vec3(.023,.08,.102)*(.6+big+vein),woods*mix(.66,.93,overview)*(1.-stone));
   float fine=1.-smoothstep(35.,160.,dst);
   float packedSnow=track*smoothstep(.1,.77,norm.y);
   float fluct=.067*sin(uv.x*2.7+uv.y*.42+4.*big)+.053*sin(uv.x*.8-uv.y*1.62);
   tint*=1.+(ripples*.21+fluct*.31)*fine+packedSnow*(.067+.028*fine*sin(P.x*42.+P.z*27.+.27*grains.x));
   tint*=mix(vec3(.58,.68,.86),vec3(1.),.43+relief*.56);
   // La neige s'interrompt dans le Grésivaudan. La BD ORTHO de l'IGN est
   // projetée en Lambert-93 sur la vallée, y compris au-delà des falaises.
   vec2 ortho=vec2(P.x+7000.,8000.-P.z)/16000.;
   vec3 photoLow=texture2D(valley,ortho).rgb;
   float maskLow=1.-smoothstep(.41,.5,max(abs(ortho.x-.5),abs(ortho.y-.5)));
   float snowline=smoothstep(510.,885.,P.y+75.*(vein-.5)+43.*(big-.5));
   float luma=dot(photoLow,vec3(.2126,.7152,.0722));
   vec3 plain=mix(vec3(luma),photoLow,.55)*vec3(.92,1.02,1.12)+vec3(.022,.036,.051);
   plain=mix(vec3(.067,.093,.135)*(.42+big),plain,maskLow)*(.63+.55*sunLight);
   tint=mix(plain,tint,max(snowline,stone*.81));
   if(mood==1.)tint*=mix(vec3(.92,.68,.85),vec3(1.48,.78,.48),sunLight);
   if(mood==2.)tint*=vec3(.075,.124,.248);
   if(mood==3.)tint=mix(tint,vec3(.43,.58,.75)*(.41+.61*relief),.32);
   float d=dot(norm,dir);
   float castShade=smoothstep(.04,.24,d)*(1.-getShadowMask());
   tint*=mix(vec3(1.),vec3(.27,.40,.65),castShade*.87);
   if(mood==2.){
    vec3 beam=P-cameraPosition;
    float focus=smoothstep(.61,.95,dot(normalize(beam),-vec3(viewMatrix[0][2],viewMatrix[1][2],viewMatrix[2][2])));
    tint+=vec3(.41,.44,.49)*focus*(1.-smoothstep(8.,56.,dst));
   }
   outgoingLight=tint;
   #include <opaque_fragment>`).replace('#include <fog_fragment>',`
    float ndist=length(P-cameraPosition);
    float dens=mood==3.?.0027:mood==2.?.00032:mood==1.?.000121:.000094;
    float haze=1.-exp(-ndist*mix(dens,.000067,overview));
    gl_FragColor.rgb=mix(gl_FragColor.rgb,fogColor,min(.974,haze));
   `);
 };
 // Chaque tuile haute résolution repose sur la grille LiDAR à 2 mètres.
 function chunk(x,z,w,h,step,skirt){
  const n=Math.round(w/step),m=Math.round(h/step),stride=n+1;
  const count=(n+1)*(m+1)+(skirt?(n+m+2)*2:0);
  const pos=new Float32Array(count*3),normal=new Float32Array(count*3),curve=new Float32Array(count);
  const ids=new (count>65535?Uint32Array:Uint16Array)(6*(n*m+(skirt?2*(n+m):0)));
  const at=geo.at,s=step===2?3:step;
  let k=0,t=0;
  for(let i=0;i<=m;i++)for(let j=0;j<=n;j++){
   const a=x+j*step,b=z+i*step,c=at(a,b);
   const l=at(a-s,b),r=at(a+s,b),u=at(a,b-s),v=at(a,b+s);
   const dx=l-r,dz=u-v,f=1/Math.sqrt(dx*dx+dz*dz+4*s*s);
   pos[3*k]=a;pos[3*k+1]=c;pos[3*k+2]=b;
   normal[3*k]=dx*f;normal[3*k+1]=s*2*f;normal[3*k+2]=dz*f;
   curve[k]=Math.tanh((4*c-l-r-u-v)/(s*.54))*.53;
   if(i&&j){ids[t++]=k-stride-1;ids[t++]=k-1;ids[t++]=k;ids[t++]=k-stride-1;ids[t++]=k;ids[t++]=k-stride}
   k++;
  }
  function edge(start,inc,steps){
   for(let j=0;j<=steps;j++){
    const a=start+inc*j;
    for(let d=0;d<3;d++){pos[3*k+d]=pos[3*a+d]-(d===1?10:0);normal[3*k+d]=normal[3*a+d]}
    curve[k]=curve[a];
    if(j){ids[t++]=a-inc;ids[t++]=a;ids[t++]=k;ids[t++]=a-inc;ids[t++]=k;ids[t++]=k-1}
    k++;
   }
  }
  if(skirt){edge(0,1,n);edge(n,stride,m);edge(m*stride+n,-1,n);edge(m*stride,-stride,m)}
  const g=new T.BufferGeometry();
  for(const [name,v,num]of [['position',pos,3],['normal',normal,3],['curve',curve,1]])g.setAttribute(name,new T.BufferAttribute(v,num));
  g.setIndex(new T.BufferAttribute(ids,1));g.computeBoundingSphere();g.computeBoundingBox();return g;
 }
 const meshes=[];
 function mesh(g){const o=new T.Mesh(g,mat);o.receiveShadow=true;scene.add(o);meshes.push(o);return o}
 const tiles=[];
 for(let z=-3000;z<2000;z+=200)for(let x=-3000;x<3000;x+=200){
  const rough=chunk(x,z,200,200,10,true);tiles.push({x,z,rough,o:mesh(rough)});
 }
 for(const [x,z,w,h] of [[-24000,-24000,48000,21000],[-24000,2000,48000,22000],[-24000,-3000,21000,5000],[3000,-3000,21000,5000]]){
  mesh(chunk(x,z,w,h,100,true)).renderOrder=2;
 }
 const cache=new Set();
 function lod(cam){
  for(const t of tiles){
   const d2=(t.x+100-cam.position.x)**2+(t.z+100-cam.position.z)**2;
   if(d2<340*340&&cam.position.y<geo.at(t.x+100,t.z+100)+490){
    if(!t.fine)t.fine=chunk(t.x,t.z,200,200,2,true);
    cache.delete(t);cache.add(t);t.o.geometry=t.fine;
   }else t.o.geometry=t.rough;
  }
  while(cache.size>40){
   const t=cache.values().next().value;cache.delete(t);t.fine.dispose();t.fine=null;
  }
 }
 let previous='';
 function update(camera,dt,time,weather,map,focus){
  const id=weather+(map?'m':'r');
  if(id!==previous){
   previous=id;climate=climates[weather]||climates.day;
   overview.value=map?1:0;fog.color.setHex(climate.fog);
   fog.density=map?.00013:climate.density*(weather==='snow'?.8:.52);
   sun.fromArray(climate.sun).normalize();mood.value=climate.n;
   hemi.color.setHex(climate.sky);hemi.groundColor.setHex(climate.ground);hemi.intensity=climate.diffuse;
   rim.color.setHex(climate.sky);rim.intensity=climate.rim;
   light.color.setHex(climate.keyColor);light.intensity=climate.key;
   weatherSnow.setClimate(climate.flakes,climate.wind);
  }
  airTime.value=time;sky.position.copy(camera.position);
  const radius=map?250:52;
  if(light.shadow.camera.right!==radius){
   Object.assign(light.shadow.camera,{left:-radius,right:radius,top:radius,bottom:-radius,near:1,far:radius*7});
   light.shadow.camera.updateProjectionMatrix();light.shadow.needsUpdate=true;
  }
  light.target.position.copy(focus);light.position.copy(focus).addScaledVector(sun,radius*3);
  light.shadow.autoUpdate=!map||camera.position.distanceTo(focus)<600;
  if(map&&light.shadow.autoUpdate)fog.density=.00037;else if(map)fog.density=.000119;
  weatherSnow.update(camera,dt);lod(camera);
 }
 // Match the triangles actually rendered, so markings don't sink into coarse tiles.
 function height(x,z){
  if(x<-3000||x>=3000||z<-3000||z>=2000)return geo.at(x,z);
  const tile=tiles[Math.floor((z+3000)/200)*30+Math.floor((x+3000)/200)];
  const step=tile.o.geometry===tile.fine?2:10;
  const a=Math.floor(x/step)*step,b=Math.floor(z/step)*step,u=(x-a)/step,v=(z-b)/step;
  const h00=geo.at(a,b),h11=geo.at(a+step,b+step);
  return u>v?h00*(1-u)+geo.at(a+step,b)*(u-v)+h11*v:
   h00*(1-v)+geo.at(a,b+step)*(v-u)+h11*u;
 }
 return {update,meshes,height};
}
window.alpine=alpine;
})();
