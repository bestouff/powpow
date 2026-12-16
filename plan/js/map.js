(()=>{
'use strict';
window.skiMap=function(T,geo,canvas,surface,camera,api,ink,height){
 const {clamp}=Course,ctx=canvas.getContext('2d'),v=new T.Vector3(),focus=new T.Vector3();
  const colors={green:'#148f57',blue:'#0673dd',red:'#dd2636',black:'#121d30'};
  const runColor=run=>colors[run.difficulty]||'#65727b';
 const base=()=>({x:-430,z:-422,y:1105,yaw:.61,pitch:.85,r:Math.max(1130,(innerWidth<740?1610:2410)*innerHeight/innerWidth)});
 let dest=base(),pose={...dest},active=true,id=api.selected,choice=-1,mouse=null,drag=null,items=[],targets=[],lift=-1;
 let w=innerWidth,h=innerHeight;
 const project=(x,y,z)=>{v.set(x,y,z).project(camera);return [(v.x+1)*w*.5,(1-v.y)*h*.5,v.z]};
 const pt=([x,y])=>project(x-geo.x0,height(x-geo.x0,geo.y0-y)+7,geo.y0-y);
 const near=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
 const stations=Object.entries(geo.station.places).map(([name,point])=>({name,point}));
 const top=geo.lifts.find(l=>/Sauzet/i.test(l.name));
 if(top)stations.push({name:'Sommet du Sauzet',point:top.points.at(-1)});
 function goto(x,z,r,yaw=dest.yaw,pitch=.83){
  dest={x,z,r,yaw,pitch,y:geo.at(x,z)};
 }
 function track(i){
  api.sector?.(null);lift=-1;choice=-1;id=i;mouse=null;
  const r=geo.runs[i],x=r.nodes.map(p=>p.x),z=r.nodes.map(p=>p.z);
  const a=Math.max(...x),b=Math.min(...x),c=Math.max(...z),d=Math.min(...z);
  goto((a+b)*.5,(c+d)*.5,clamp(Math.hypot(c-d,a-b)*Math.max(1.32,2.06*h/w),253,base().r));
 }
 function selectLift(i){
  api.sector?.(null);lift=i;choice=-1;mouse=null;api.focusLift?.(i);const l=geo.lifts[i],a=l.points[0],b=l.points.at(-1);
  goto((a[0]+b[0])*.5-geo.x0,geo.y0-(a[1]+b[1])*.5,clamp(near(a,b)*Math.max(1.46,2.35*h/w),208,base().r));
 }
 function sector(s){
  const [x,y]=s.point;lift=-1;api.focusLift?.(null);choice=-1;mouse=null;
  api.sector(s.name);
  // Un point de vue par belvédère, centré sur les volumes du plateau.
  const shot=/Sauzet/.test(s.name)?[97,-1.62,.26,0,0]:
   /Gaudes/.test(s.name)?[259,1.35,.49,57,0]:
   /[éeÉ]glise/.test(s.name)?[105,1.17,.29,0,0]:
   /[gG]are/.test(s.name)?[112,1.1,.41,0,0]:
   /[dD]écol/.test(s.name)?[110,-2.16,.22,0,0]:
   [168,1.05,.33,0,0];
  goto(x-geo.x0+shot[3],geo.y0-y+shot[4],shot[0],shot[1],shot[2]);
  dest.y+=7;
 }
 const reset=()=>{api.sector?.(null);lift=-1;choice=-1;mouse=null;dest=base();api.focusLift?.(null)};
 addEventListener('resize',reset);
 const hit=(x,y)=>{
  let min=10,found=null;
  for(const s of targets)if(x>=s.x&&x<=s.x+s.w&&y>=s.y&&y<=s.y+s.h)return s.item;
  for(const item of items)for(let i=1;i<item.line.length;i++){
   const a=item.line[i-1],b=item.line[i];if(a[2]>1||b[2]>1||a[2]<-1||b[2]<-1)continue;
   const dx=b[0]-a[0],dy=b[1]-a[1],t=clamp(((x-a[0])*dx+(y-a[1])*dy)/(dx*dx+dy*dy||1),0,1);
   const d=Math.hypot(a[0]+dx*t-x,a[1]+dy*t-y)+(item.lift?2:0);
   if(d<min&&ink.visible(a.map((v,j)=>v+(b[j]-v)*t))){min=d;found=item}
  }
  return found;
 };
 const pan=(x,y)=>{
  const s=dest.r*.89/innerHeight,c=Math.cos(dest.yaw),a=Math.sin(dest.yaw);
  dest.x=clamp(dest.x-s*(x*c+y*a/Math.sin(dest.pitch)),-2700,2300);
  dest.z=clamp(dest.z-s*(-x*a+y*c/Math.sin(dest.pitch)),-2400,1600);
  dest.y=geo.at(dest.x,dest.z);
 };
 surface.oncontextmenu=e=>e.preventDefault();
 // Un doigt ou la souris : tourner et incliner. Deux doigts : pincer pour zoomer, glisser pour déplacer.
 const touches=new Map();let pinch=null;
 const zoomAt=(factor,cx,cy)=>{
  const r=dest.r;dest.r=clamp(r*factor,45,base().r*1.4);
  const s=(dest.r-r)/dest.r;pan((cx-w*((w<740||api.place)?.5:.651))*s,(cy-h*(w<740?.427:.49))*s);
 };
 const pair=()=>{const [a,b]=[...touches.values()];return {x:(a.x+b.x)/2,y:(a.y+b.y)/2,d:Math.hypot(a.x-b.x,a.y-b.y)||1}};
 surface.onpointerdown=e=>{
  if(!active)return;
  surface.setPointerCapture(e.pointerId);mouse=null;
  touches.set(e.pointerId,{x:e.clientX,y:e.clientY});
  if(touches.size===2){drag=null;pinch=pair();return}
  if(touches.size>2)return;
  drag={x:e.clientX,y:e.clientY,pan:e.button===2||e.shiftKey,len:0};
 };
 surface.onpointermove=e=>{
  if(!active)return;
  const x=e.clientX,y=e.clientY;
  if(touches.has(e.pointerId))touches.set(e.pointerId,{x,y});
  if(pinch&&touches.size>=2){
   const now=pair();
   pan(now.x-pinch.x,now.y-pinch.y);
   zoomAt(pinch.d/now.d,now.x,now.y);
   pinch=now;mouse=null;return;
  }
  if(!drag){if(e.pointerType==='mouse')mouse={x,y};return}
  const dx=x-drag.x,dy=y-drag.y;drag.len+=Math.hypot(dx,dy);
  if(drag.pan)pan(dx,dy);
  else {dest.yaw-=dx*.006;dest.pitch=clamp(dest.pitch+dy*.004,.29,1.51)}
  drag.x=x;drag.y=y;
 };
 const release=e=>{
  touches.delete(e.pointerId);
  if(pinch){if(touches.size<2)pinch=null;drag=null;return}
  if(!drag)return;
  if(e.type==='pointerup'&&drag.len<(e.pointerType==='mouse'?6:12)&&!drag.pan){
   const item=hit(e.clientX,e.clientY);
   if(item?.sector)sector(item.sector);
   else if(item?.lift)selectLift(item.index);
   else if(item){api.pick(item.index);track(item.index)}
  }
  drag=null;
 };
 surface.onpointerup=release;
 surface.onpointercancel=e=>{release(e);mouse=null};
 surface.onpointerleave=()=>{mouse=null};
 surface.ondblclick=()=>{if(active)reset()};
 surface.onwheel=e=>{
  if(!active)return;e.preventDefault();
  zoomAt(Math.exp(clamp(e.deltaY*.00155,-.4,.4)),e.clientX,e.clientY);
  mouse=null;
 };
 function update(dt){
  w=innerWidth;h=innerHeight;
  const ratio=Math.min(2,devicePixelRatio);
  if(canvas.width!==Math.round(w*ratio)||canvas.height!==Math.round(h*ratio)){
   canvas.width=Math.round(w*ratio);canvas.height=Math.round(h*ratio);ctx.setTransform(ratio,0,0,ratio,0,0);
  }
  for(const k in pose)pose[k]+=(dest[k]-pose[k])*(1-Math.exp(-dt*(drag?22:6.2)));
  const {x,y,z,r,yaw,pitch}=pose;
  focus.set(x,y,z);
  camera.position.set(x+r*Math.sin(yaw)*Math.cos(pitch),y+r*Math.sin(pitch),z+r*Math.cos(yaw)*Math.cos(pitch));
  const eye=camera.position;
  eye.y=Math.max(eye.y,geo.at(eye.x,eye.z)+30);
  camera.fov=48;camera.near=Math.max(.6,r*.001);
  camera.setViewOffset(w,h,w<740||api.place?0:-w*.151,h*(w<740?.073:.01),w,h);
  camera.lookAt(focus);camera.updateMatrixWorld();return focus;
 }
 function draw(time){
  ctx.clearRect(0,0,w,h);
  ink.begin(w,h);
  if(api.place&&pose.r<560){items=[];targets=[];surface.style.cursor=drag?'grabbing':'grab';return}
  ctx.lineJoin='round';ctx.lineCap='round';
  items=[];targets=[];
  const compact=w<740;
  for(const [index,l] of geo.lifts.entries())items.push({index,lift:true,line:l.points.map(pt)});
  for(const [index,r] of geo.runs.entries())items.push({index,line:r.nodes.map(p=>project(p.x,height(p.x,p.z)+1,p.z))});
  const visible=p=>p[2]<1&&p[2]>-1&&p[0]>0&&p[0]<w&&p[1]>0&&p[1]<h;
  function stroke(col,thick,dash=[]){ctx.strokeStyle=col;ctx.lineWidth=thick;ctx.setLineDash(dash);ctx.stroke();ctx.setLineDash([])}
  function dot(a,rad,col,border='#fff8e6'){
   if(!visible(a)||!ink.visible(a))return;
   ctx.beginPath();ctx.arc(a[0],a[1],rad,0,Math.PI*2);ctx.fillStyle=col;ctx.fill();stroke(border,1.7);
  }
  const boxes=[];
  function label(p,name,color,item,above=30,priority=false){
   if(!visible(p)||!priority&&!ink.visible(p))return;
   ctx.font='700 '+(compact?11:13)+'px "DM Sans"';
   const len=ctx.measureText(name).width+18,x=Math.round(p[0]-len*.5),y=Math.round(p[1]-above-12);
   if(!priority&&(x<0||x+len>w||y<0||y+24>h||boxes.some(b=>x<b[0]+b[2]+3&&x+len>b[0]-3&&Math.abs(y-b[1])<28)))return;
   boxes.push([x,y,len]);
   if(item)targets.push({item,x,y,w:len,h:24});
   ctx.beginPath();ctx.moveTo(p[0],p[1]);ctx.lineTo(p[0],y+12);stroke(color,1.7);
   ctx.beginPath();ctx.roundRect(x,y,len,24,5);ctx.fillStyle=color;ctx.fill();stroke('#fff7e2',1.25);
   ctx.fillStyle='#fffaee';ctx.textAlign='center';ctx.fillText(name,p[0],y+16.5);
   if(!priority)dot(p,3.8,color);
  }
  const route=items.find(a=>!a.lift&&a.index===id);
  function paint(item){
   const {line,index}=item,selected=item.lift?index===lift:index===id&&lift<0;
   const r=item.lift?geo.lifts[index]:geo.runs[index],hot=selected||item===choice;
   if(!line.length)return;
   const stroke=(color,width,dash=[],alpha=1)=>ink.line(line,color,width,dash,alpha);
   const dash=r.estimated?[5,6]:[];
   const col=item.lift?'#243443':runColor(r);
   if(hot){stroke('#2a303ee0',9,dash);stroke('#fff4cf',6.5,dash);stroke(selected?'#ffb11a':col,4,dash)}
   else{
    const alpha=clamp((pose.r-78)/405,.18,.97);
    if(item.lift){stroke('#fff9ecab',3.3,[],alpha);stroke(col,1.9,[6,4],alpha)}
    else {stroke('#fffff2de',compact?3:4.7,dash,alpha);stroke(col,compact?1.7:2.9,dash,alpha)}
   }
   if(item.lift&&pose.r>340||hot){dot(line[0],hot?5:3,col);dot(line.at(-1),hot?5:3,col)}
  }
  for(const a of items)if(!a.lift)paint(a);
  for(const a of items)if(a.lift)paint(a);
  const state=window.Ouverture;
  if(state)for(const a of items){
   const col=state.color((a.lift?geo.lifts:geo.runs)[a.index].status);
   // Piste : au milieu du tracé. Remontée : au départ, en bas.
   const p=a.lift?a.line[0]:a.line[Math.floor(a.line.length*.5)];
   if(col&&p){dot(p,compact?6:7.2,'#1d2a33cc','#1d2a33cc');dot(p,compact?4.8:5.8,col,'#fffdf5')}
  }
  const selected=lift<0?route:items[lift];if(selected)paint(selected);
  if(lift<0&&geo.runs[id]){
   const r=geo.runs[id],p=r.nodes[Math.floor((time*.104%1)*r.nodes.length)];
   dot(project(p.x,height(p.x,p.z)+2,p.z),5.5,'white','#bb421b');
  }
  if(selected&&(pose.r>215||lift>=0)){
   const r=lift<0?geo.runs[id]:geo.lifts[lift],line=selected.line;
   label(line[Math.floor((line.length-1)*.52)],r.name, '#be431e',selected,31);
  }
  if(pose.r>330)for(const s of stations){
   const p=pt(s.point);label(p,s.name.toUpperCase()+(compact?'':'  ·  '+Math.round(geo.height(...s.point))+' m'),'#0a3b33',{sector:s},/Sauzet|Église/.test(s.name)?31:-30);
  }
  if(pose.r<650&&pose.r>190&&!compact&&!api.place){
   label(pt([926027,6472633]),'Jardin d’enfants ≈','#186248',null,33);
  }
  if(pose.r<1670&&pose.r>195&&!compact&&!api.place)for(const a of items.filter(a=>a.lift&&a.index!==lift)){
   const r=geo.lifts[a.index],mid=a.line[Math.floor(a.line.length/2)];
   label(mid,r.name,'#245448',a,23);
  }
  choice=mouse&&hit(mouse.x,mouse.y);
  surface.style.cursor=drag?'grabbing':choice?'pointer':'grab';
  if(choice&&!choice.sector){
   const r=(choice.lift?geo.lifts:geo.runs)[choice.index];
   paint(choice);
   const st=window.Ouverture?.label(r.status,choice.lift?'lift':'run');
    label([clamp(mouse.x,95,w-95),Math.max(56,mouse.y),0],r.name+(r.estimated?' *':'')+(st?' · '+st:''),choice.lift?'#192936':runColor(r),null,33,true);
  }
 }
 return {track,selectLift,reset,village:(name=stations[0].name)=>sector(stations.find(s=>s.name===name)||stations[0]),update,draw,enable(on){active=on;canvas.style.visibility=on?'visible':'hidden';surface.style.cursor=on?'grab':'default';drag=mouse=null}};
};
})();
