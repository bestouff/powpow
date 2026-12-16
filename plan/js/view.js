(()=>{
'use strict';
const T=THREE,C=Course,{clamp,smooth}=C,{abs,max,min,sin,cos,atan2,exp}=Math;
function gates(scene,geo){
 let group=new T.Group();scene.add(group);
 const white=0xfff9df,blue=0x057974,red=0xe74921;
 const rod=new T.CylinderGeometry(.047,.054,1,7),flag=new T.BoxGeometry(1,1,.054);
 const ink=new Map();
 function material(color){
  if(!ink.has(color))ink.set(color,new T.MeshLambertMaterial({color,emissive:color,emissiveIntensity:.23}));
  return ink.get(color);
 }
 const finish=document.createElement('canvas');finish.width=1536;finish.height=144;
 const ctx=finish.getContext('2d'),tex=new T.CanvasTexture(finish);tex.colorSpace=T.SRGBColorSpace;tex.anisotropy=4;
 const sign=new T.MeshBasicMaterial({map:tex,side:T.DoubleSide}),plane=new T.PlaneGeometry(1,1);
 function build(){
  group.clear();const r=C.run;
  function put(shape,col,f,h,w,a,b=1){
   const o=new T.Mesh(shape,col.isMaterial?col:material(col));
   o.position.set(f.x,h,f.z);o.scale.set(w,a,b);o.rotation.y=atan2(-f.dx,-f.dz);group.add(o);
   o.castShadow=true;return o;
  }
  for(const [i,g] of C.gates.entries()){
   const col=i%2?blue:red;
   for(const side of [-1,1]){
    const f=r.frame(g.d,g.x+side*g.w),y=geo.at(f.x,f.z);
    put(rod,col,f,y+1.05,1,3.55);
    put(rod,white,f,y+.86,1.05,.46);
    put(flag,col,r.frame(g.d,g.x+side*(g.w+.49)),y+2.18,1,1.06);
    // Deux chevrons blancs indiquent l'intérieur de la porte.
    for(const dir of [-1,1]){
     const chevron=put(flag,white,r.frame(g.d,g.x+side*(g.w+.49)),y+2.18+.153*dir,.485,.127,1.10);
     chevron.rotateZ(.79*dir*side);
    }
   }
  }
  ctx.fillStyle='#0e5546';ctx.fillRect(0,0,1536,144);
  for(let i=0;i<5;i++)for(let j=0;j<4;j++)for(const x of [0,1356]){
   ctx.fillStyle=(i+j)%2?'#fff5df':'#172a39';ctx.fillRect(x+36*i,36*j,36,36);
  }
  ctx.fillStyle='#fff5df';ctx.font='700 103px "Barlow Condensed"';ctx.textAlign='center';
  ctx.fillText('ARRIVÉE   /   '+r.name.toUpperCase(),768,108,1130);tex.needsUpdate=true;
  const d=C.length-3,w=r.width*.93;
  const top=max(...[-w,0,w].map(x=>r.alt(d,x)))+5.25;
  for(const s of [-1,1]){
   const f=r.frame(d,w*s),y=geo.at(f.x,f.z);
   put(rod,0x293d49,f,(top+y)/2,3,top-y+2);
   put(rod,red,f,y+1,7,3.5);
  }
  put(plane,sign,r.frame(d),top,w*2,w*.189);
 }
 return {group,build};
}
function flakes(scene,geo){
 const count=910,coords=new Float32Array(count*3),size=new Float32Array(count),speed=new Float32Array(count*3),life=new Float32Array(count);
 let head=0,prev=null,write=0,acc=0;
 const pts=new T.BufferGeometry(),vec=new T.BufferAttribute(coords,3);pts.setAttribute('position',vec);pts.setAttribute('scale',new T.BufferAttribute(size,1));
 const mat=new T.ShaderMaterial({transparent:true,depthWrite:false,uniforms:{vp:{value:700}},
 vertexShader:`attribute float scale;uniform float vp;varying float vis;
 void main(){vec4 p=modelViewMatrix*vec4(position,1.);gl_Position=projectionMatrix*p;gl_PointSize=clamp(scale*vp/max(.3,-p.z),1.,122.);vis=smoothstep(.03,.81,-p.z)*min(1.,scale*30.);}`,
 fragmentShader:`varying float vis;void main(){float a=length(gl_PointCoord-.5)*2.;gl_FragColor=vec4(.932,.97,1.,vis*.8*(1.-smoothstep(.1,1.,a)));}`});
 const particles=new T.Points(pts,mat);particles.frustumCulled=false;scene.add(particles);
 const trail=new T.BufferGeometry(),arr=new Float32Array(18*1100);
 trail.setAttribute('position',new T.BufferAttribute(arr,3));
 const line=new T.Mesh(trail,new T.MeshBasicMaterial({transparent:true,opacity:.32,depthWrite:false,color:0x50709a,side:T.DoubleSide,polygonOffset:true,polygonOffsetFactor:-2}));line.frustumCulled=false;scene.add(line);
 return (p,dt)=>{
  particles.visible=line.visible=!!p;
  if(!p){life.fill(0);prev=null;arr.fill(0);trail.attributes.position.needsUpdate=true;return}
  const f=C.run.frame(p.d,p.u);
  if(prev&&prev.d>p.d){life.fill(0);prev=null;arr.fill(0);trail.attributes.position.needsUpdate=true}
  const carve=abs(p.lean);
  if(!p.flight){
   if(prev&&p.d>prev.d&&p.d-prev.d<6){
    const steps=Math.ceil((p.d-prev.d)/.4);
    let a=prev;
    for(let i=1;i<=steps;i++){
     const x=prev.x+(p.x-prev.x)*i/steps,d=prev.d+(p.d-prev.d)*i/steps;
     const b={x,d},w=.069+.101*carve;
     const side=(o,z)=>{const a=C.run.frame(o.d,o.x+w*z);return [a.x,geo.at(a.x,a.z)+.037,a.z]};
     const l=side(a,-1),r=side(a,1),v=side(b,-1),h=side(b,1);
     arr.set([...l,...r,...v,...r,...h,...v],(write++%1100)*18);a=b;
    }
    trail.attributes.position.needsUpdate=true;
   }
   prev={x:p.x,d:p.d};
   acc+=dt*(75+carve*448+730*p.landing+180*p.boost);
   while(acc>=1){
    acc--;
    const i=head++%count,j=i*3,r=Math.random(),t=Math.random(),u=Math.random();
    life[i]=.11+.35*r;coords[j]=f.x+(t-.5)*.37-.3*f.dx;coords[j+1]=p.y+.11;coords[j+2]=f.z-.3*f.dz;
    const side=-7*p.lean*u+(r-.5)*3,along=p.speed*(.4+t*.47);speed[j]=along*f.dx-side*f.dz;speed[j+1]=u*(1.9+3.1*carve+4*p.landing)-sin(p.pitch)*p.speed*(.39+t*.49);
    speed[j+2]=along*f.dz+side*f.dx;
   }
  }else prev=null;
  for(let i=0;i<count;i++){
   const j=i*3;
   if(life[i]>0){
    life[i]-=dt;
    speed[j+1]-=9.8*dt;
    coords[j]+=speed[j]*dt;coords[j+1]+=speed[j+1]*dt;coords[j+2]+=speed[j+2]*dt;
    size[i]=max(0,life[i])*(i%4?.21:.73);
   }else size[i]=0;
  }
  vec.needsUpdate=pts.attributes.scale.needsUpdate=true;
 };
}
window.buildView=function(geo,images,api){
 const screen=document.querySelector('#scene');
 const renderer=new T.WebGLRenderer({canvas:screen,antialias:true,powerPreference:'high-performance',alpha:false});
 const gl=renderer.getContext(),info=gl.getExtension('WEBGL_debug_renderer_info');
 const high=!(info&&/swiftshader|llvmpipe/i.test(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)));
 renderer.shadowMap.enabled=true;renderer.shadowMap.type=T.PCFSoftShadowMap;
 const scene=new T.Scene(),camera=new T.PerspectiveCamera(54,innerWidth/innerHeight,.12,36000);
 const mountain=alpine(T,scene,geo,images,high);
 const ink=mapInk(T,camera,mountain.meshes);
 const map=skiMap(T,geo,document.querySelector('#plan'),screen,camera,api,ink,mountain.height);
 function resize(){
  renderer.setPixelRatio(Math.min(1.7,devicePixelRatio,(high?2840:1120)/innerWidth));
  renderer.setSize(innerWidth,innerHeight,false);
  camera.aspect=innerWidth/innerHeight;camera.updateProjectionMatrix();
 }
 resize();addEventListener('resize',resize);
 const woods=woodland(T,scene,geo);
 const station=createStation(T,scene,geo,images),air=createIcare(T,scene,geo,screen);
 const rider=createJulien(T);scene.add(rider.group);
 const spray=flakes(scene,geo),markers=gates(scene,geo);
 const look=new T.Vector3(),cam=new T.Vector3(),offset=new T.Vector3(),forward=new T.Vector3();
 let fresh=true,angle=0,pitch=0,alt=0,t=0,last=null,bank=0;
 function chase(p,dt){
  const r=C.run,d=p.d,f=r.frame(d,p.u);
  const a=r.frame(d-5),b=r.frame(d+12),yaw=atan2(-f.dx,-f.dz),aim=atan2(-(b.x-a.x),-(b.z-a.z));
  const racer=rider.group;
  racer.position.set(f.x,p.y+.065,f.z);
  racer.rotation.set(0,yaw-atan2(p.vx,max(7,p.speed))-p.turn,0);
  racer.quaternion.setFromAxisAngle(offset.set(0,1,0),yaw);
  racer.rotateZ(p.bank*(1-p.air));racer.rotateX(-p.pitch+p.roll);
  racer.rotateY(-atan2(p.vx,max(7,p.speed))-p.turn);
  if(p.air>0){offset.set(0,.69*p.air,0).applyQuaternion(racer.quaternion);racer.position.y+=.69*p.air;racer.position.sub(offset)}
  rider.update({...p,dt,crouch:min(1,p.tuck+.63*p.charge+.32*p.landing)});
  const follow=k=>fresh?1:1-exp(-dt*k);
  const incline=atan2(r.alt(d-7,p.u*.65)-r.alt(d+18,p.u*.65),25);
  pitch+=(clamp(incline,-.10,.77)-pitch)*follow(7.5);
  alt+=((p.y-p.lift*.46)-alt)*follow(19);
  bank+=(-p.lean*.042-bank)*follow(5);
  forward.lerp(offset.set(-sin(aim),0,-cos(aim)),follow(9.4)).normalize();
  const back=[5.33,7.58,4.35][angle]+p.boost*.45-p.charge*.58;
  const side=[0,0,1.55][angle]+.095*p.vx;
  cam.set(f.x-forward.x*back-forward.z*side,alt+back*Math.tan(pitch)+[2.05,3.95,1.48][angle]-.3*p.charge,f.z-forward.z*back+forward.x*side);
  cam.y=max(cam.y,geo.at(cam.x,cam.z)+1.2);
  if(fresh){camera.clearViewOffset();camera.near=.105}
  camera.position.copy(cam);
  const lead=back*.82;
  look.set(f.x+forward.x*lead,alt+1.07-lead*Math.tan(pitch)+p.lift*.19,f.z+forward.z*lead);
  camera.lookAt(look);camera.rotateZ(bank);
  camera.fov+=(51+smooth(6,39,p.speed)*15+p.boost*6-3.8*p.charge-1.6*p.landing-camera.fov)*follow(7.6);
  camera.updateProjectionMatrix();
  spray(p,dt);fresh=false;
  return racer.position;
 }
 // Balade de la gare aval à la gare amont. L'altitude de la caméra suit le terrain
 // filtré sur quelques mètres pour garder les pylônes et les sièges à l'image.
 function fly(tour){
  const {a,b,length,q}=tour;
  const dx=(b[0]-a[0])/length,dz=(a[1]-b[1])/length,r=clamp(length*.094,4.2,29);
  const x0=a[0]-geo.x0,z0=geo.y0-a[1];
  function target(d,s,h,out){
   const x=x0+dx*d-dz*s,z=z0+dz*d+dx*s;
   let y=0;
   for(let j=-4;j<=4;j++)y+=geo.at(x+dx*j*r*.12,z+dz*j*r*.12);
   return out.set(x,y/9+h,z);
  }
  const along=q*length;
  target(along,0,r*.13+1.5,look);
  const swing=.52+.19*Math.sin(q*5.2);
  target(along-r*1.04,r*swing,r*.64+3.1,cam);
  cam.y=max(cam.y,look.y+1.9+r*.18);
  camera.clearViewOffset();camera.near=.23;camera.fov=61;camera.updateProjectionMatrix();camera.position.copy(cam);camera.lookAt(look);
  return look;
 }
 function draw(p,weather,dt,tour=null){
  t+=dt;
  const flight=api.place==='Vol libre'&&!p&&!tour,overview=!flight&&!p&&!tour;
  if(overview!==last){
   last=overview;fresh=true;
   map.enable(overview);

   spray(null,0);
  }
  markers.group.visible=rider.group.visible=!!p;
  air.update(dt,t,flight,weather);
  const focus=flight?air.follow(camera,dt):tour?fly(tour):overview?map.update(dt):chase(p,dt);
  mountain.update(camera,dt,t,weather,overview,focus);
  woods(camera,weather,overview);station.update(t,camera,weather);
  renderer.render(scene,camera);
  if(overview){map.draw(t);ink.render(renderer)}
 }
 return {draw,renderer,camera,map,air,
  start(){markers.build();spray(null,0);fresh=true},
  change(){angle=(angle+1)%3}
 };
};
})();
