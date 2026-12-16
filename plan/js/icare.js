/* Vol panoramique à Saint-Hilaire. Le trajet est une création pour le jeu. */
(function(G){
'use strict';
G.createIcare=function(T,scene,geo,canvas){
 const {sin,cos,PI,abs,max,min}=Math;
 const V=T.Vector3,clamp=Course.clamp;
 // Profil double peau. Le bord d'attaque est à -Z, les extrémités en retrait.
 function point(u,v,top){
  const chord=2.83*Math.sqrt(1-.872*u*u);
  const scallop=.5+.5*cos(u*PI*32+PI);
  const air=Math.sqrt(Math.max(0,v))*(1-v);
  return [u*5.58,
   6.84-2.57*u*u-.47*u**6+.34*sin(PI*v)+air*chord*(top?.28+.049*scallop:-.085-.025*scallop)-.13*v,
   (v-.47)*chord+u*u*1.03];
 }
 function glider(palette,detailed){
  const root=new T.Group();scene.add(root);
  const pos=[],rgb=[],idx=[];
  function quad(a,b,c,d,shade,k){
   const col=new T.Color(shade).multiplyScalar(k),start=pos.length/3;
   for(const p of [a,b,c,d]){pos.push(...p);rgb.push(col.r,col.g,col.b)}
   idx.push(start,start+1,start+2,start+2,start+3,start);
  }
  const spans=detailed?96:32,ribs=detailed?24:8;
  for(let i=0;i<spans;i++){
   const u=2*i/spans-1,w=2*(i+1)/spans-1;
   for(let j=0;j<ribs;j++){
    const v=j/ribs,v2=(j+1)/ribs;
    const seam=abs((w+u)/2),sweep=v-.42*seam**1.8;
    const shade=seam>.93||j===ribs-1?palette[3]:seam>.86?palette[1]:
      sweep>.44&&sweep<.52?palette[3]:sweep>=.52&&sweep<.67?palette[2]:
      sweep>.67?palette[1]:seam<.115?palette[2]:palette[0];
    const k=1-.065*abs((i%3)-1)+.035*sin(i*26.7);
    quad(point(u,v,1),point(u,v2,1),point(w,v2,1),point(w,v,1),shade,k);
    if(detailed)quad(point(u,v,0),point(w,v,0),point(w,v2,0),point(u,v2,0),shade,k*.86);
    if(!i||i===spans-1){
     const x=i?w:u;
     quad(point(x,v,1),point(x,v,0),point(x,v2,0),point(x,v2,1),palette[3],1);
    }
   }
   if(detailed){
    quad(point(u,0,1),point(w,0,1),point(w,.036,0),point(u,.036,0),palette[3],.47);
    if(i%3===0)quad(point(u,.06,0),point(u,.06,1),point(u,.87,1),point(u,.87,0),palette[1],.82);
   }
  }
  const wing=new T.BufferGeometry();
  wing.setAttribute('position',new T.Float32BufferAttribute(pos,3));
  wing.setAttribute('color',new T.Float32BufferAttribute(rgb,3));wing.setIndex(idx);wing.computeVertexNormals();
  const mesh=new T.Mesh(wing,new T.MeshStandardMaterial({vertexColors:true,side:T.DoubleSide,roughness:.75,emissive:0x160b08,emissiveIntensity:.39}));
  mesh.name='Voile • Plateau des Petites Roches';root.add(mesh);
  const cord=[];
  function line(a,b){cord.push(...a,...b)}
  const materials=new Map();
  function color(col){
   if(!materials.has(col))materials.set(col,new T.MeshStandardMaterial({color:col,roughness:.73}));
   return materials.get(col);
  }
  const pilot=new T.Group();root.add(pilot);
  const shape=new T.SphereGeometry(1,detailed?12:6,detailed?10:4);
  function sphere(col,x,y,z,sx,sy,sz,pitch=0){
   const ob=new T.Mesh(shape,color(col));ob.scale.set(sx,sy,sz);ob.position.set(x,y,z);ob.rotation.x=pitch;pilot.add(ob);return ob;
  }
  function limb(col,a,b,r){
   const v=new V(...a),d=new V(...b).sub(v);v.addScaledVector(d,.5);
   const part=sphere(col,v.x,v.y,v.z,r,d.length()*.57,r);
   part.quaternion.setFromUnitVectors(new V(0,1,0),d.normalize());
  }
  sphere(0x121f29,0,.11,.17,.262,.44,.28,.4);
  if(detailed){
   sphere(palette[0],0,.21,.025,.225,.32,.184,.33);
   sphere(0x18323a,0,.19,.319,.19,.29,.097,.36);
   sphere(palette[1],0,.18,.397,.07,.29,.037,.36);
   sphere(0xffefd2,0,.64,.084,.144,.159,.155);
   sphere(0x1c2a37,0,.634,.019,.15,.087,.138);
   sphere(0x132730,0,-.074,-.20,.232,.134,.43);
   sphere(0xf24b22,0,.708,.07,.112,.112,.10);
  }
  for(const s of [-1,1]){
   const handle=[s*.36,.59,-.18];
   if(detailed){
    limb(palette[0],[s*.172,.40,.038],[s*.34,.285,-.092],.081);
    limb(palette[0],[s*.34,.285,-.092],handle,.064);
    sphere(0x1a292c,...handle,.066,.094,.069);
    limb(0x142230,[s*.115,0,-.06],[s*.124,.01,-.5],.115);
    limb(0x1c2b37,[s*.124,.01,-.5],[s*.15,-.31,-.76],.087);
    sphere(0x0b161f,s*.15,-.323,-.79,.075,.09,.16,-.45);
    limb(0x152935,[s*.21,.02,-.06],[s*.24,.69,-.08],.022);
   }
   for(const v of detailed?[.08,.38,.72]:[.34]){
    for(let i=0;i<(detailed?4:2);i++){
     const start=[s*.24,.66,-.08],mid=[s*(.53+i*.64),3.12,.87*(v-.42)];
     line(start,mid);
     const f=detailed?3:2;
     for(let j=0;j<f;j++)line(mid,point(s*((i*f+j+.52)/(f*(detailed?4:2))),v,0));
    }
   }
   for(let i=0;i<5;i++)line(handle,point(s*(.55+.088*i),.982,0));
  }
  const web=new T.BufferGeometry();web.setAttribute('position',new T.Float32BufferAttribute(cord,3));
  root.add(new T.LineSegments(web,new T.LineBasicMaterial({color:0x1d333c,transparent:true,opacity:detailed?.285:.16,depthWrite:false})));
  return {root,pilot};
 }
 const craft=[
  glider([0xff4c1e,0xffb512,0xfff6dc,0x123c3b],true),
  glider([0x0eaaab,0x173558,0xfff9da,0xe06e1f],false),
  glider([0xffbf26,0xf1351f,0xfff8ea,0x142b47],false),
  glider([0xd62d45,0x303964,0xffedd5,0x331d40],false)
 ];
 // De la prairie du décollage sud au cirque du funiculaire, virage côté vallée,
 // puis retour en longeant le plateau. Les hauteurs ne sont pas un plan de vol.
 const loop=new T.CatmullRomCurve3([
  [450,996,-18],[572,985,99],[738,947,306],[832,919,627],[679,899,839],[421,926,881],
  [395,962,662],[543,1018,432],[808,1084,311],[1060,1130,185],[1283,1152,-82],
  [1116,1132,-342],[816,1107,-362],[530,1081,-325],[338,1031,-176]
 ].map(a=>new V(...a)),true,'centripetal');
 loop.arcLengthDivisions=1200;
 const length=loop.getLength(),eye=new V(),aim=new V(),line=new V();
 let active=false,phase=0,rotation=0,height=.234,distance=18.6,drag=null,dir=0,bank=0,speed=1;
 function start(){active=true;phase=0;rotation=0;height=.283;distance=19.4;dir=0;drag=null;speed=1}
 const fingers=new Map();let spread=0;
 const gap=()=>{const [a,b]=[...fingers.values()];return Math.hypot(a[0]-b[0],a[1]-b[1])||1};
 canvas.addEventListener('pointerdown',e=>{
  if(!active)return;canvas.setPointerCapture(e.pointerId);fingers.set(e.pointerId,[e.clientX,e.clientY]);
  if(fingers.size===2){drag=null;spread=gap()}else if(fingers.size===1)drag=[e.clientX,e.clientY];
 });
 canvas.addEventListener('pointermove',e=>{
  if(!active)return;
  if(fingers.has(e.pointerId))fingers.set(e.pointerId,[e.clientX,e.clientY]);
  if(fingers.size>=2&&spread){const g=gap();distance=clamp(distance*spread/g,11.5,50);spread=g;return}
  if(!drag)return;
  rotation-=(e.clientX-drag[0])*.008;height=clamp(height+(e.clientY-drag[1])*.006,-.17,1.31);drag=[e.clientX,e.clientY];
 });
 for(const key of ['pointerup','pointercancel'])canvas.addEventListener(key,e=>{fingers.delete(e.pointerId);if(fingers.size<2)spread=0;drag=null});
 canvas.addEventListener('wheel',e=>{
  if(active){distance=clamp(distance*Math.exp(e.deltaY*.0011),11.5,50);e.preventDefault()}
 },{passive:false});
 function move(key){
  if(key==='ArrowLeft')rotation-=.083;
  if(key==='ArrowRight')rotation+=.083;
  if(key==='ArrowUp')speed=min(3,speed+.12);
  if(key==='ArrowDown')speed=max(.2,speed-.12);
 }
 function update(dt,time,on,weather){
  active=on;
  if(on){phase=(phase+dt*21*speed/length)%1;canvas.style.cursor=drag?'grabbing':'grab'}
  for(const [i,{root,pilot}] of craft.entries()){
   root.visible=on||i>0&&weather!=='snow'&&weather!=='night';if(!root.visible)continue;
   const q=on?(phase+[0,.045,.112,.92][i])%1:(time*(.0042+.00034*i)+[0,.045,.199,.831][i])%1;
   const f=loop.getPointAt(q),dv=loop.getTangentAt(q),look=loop.getTangentAt((q+.008)%1);
   const heading=Math.atan2(-dv.x,-dv.z);
   const lean=clamp(2.3*(look.x*dv.z-look.z*dv.x),-.38,.38);
   root.position.copy(f);root.position.x+=i*11;root.position.z-=i*7;
   root.position.y=max(root.position.y+Math.sin(time*.85+i)*.37+i*7,geo.at(f.x,f.z)+23);
   root.rotation.set(.035+.02*sin(time*.95+i),heading,lean+.021*sin(time*.76+i),'YXZ');
   pilot.rotation.z=-lean*.5+.03*sin(time*1.5);
   if(!i){dir=heading;bank=lean}
  }
 }
 function follow(camera,dt){
  const leader=craft[0].root.position,theta=dir+rotation;
  eye.set(sin(theta)*cos(height),sin(height),cos(theta)*cos(height)).multiplyScalar(distance).add(leader);eye.y+=1.8;
  eye.y=max(geo.at(eye.x,eye.z)+7,eye.y);
  aim.copy(leader);aim.y+=2.56;
  camera.clearViewOffset();camera.near=.23;camera.fov=52;camera.updateProjectionMatrix();camera.position.copy(eye);
  camera.lookAt(aim);camera.rotateZ(bank*.17);return leader;
 }
 return {start,update,follow,move,seek(q){phase=clamp(q,0,.9999)}};
};
})(window);
