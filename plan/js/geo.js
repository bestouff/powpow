(()=>{
'use strict';
const clamp=(v,a,b)=>Math.max(a,Math.min(v,b)),lerp=(a,b,t)=>a+(b-a)*t;
const smooth=(a,b,t)=>{t=clamp((t-a)/(b-a),0,1);return t*t*(3-2*t)};
const x0=926000,y0=6472000;
function decode(buf,w){
 const data=new Int16Array(buf);
 for(let i=0;i<data.length;i+=w)for(let k=i+1;k<i+w;k++)data[k]+=data[k-1];
 return data;
}
function sample(a,n,u,v){
 u=clamp(u,0,n-1.00001);v=clamp(v,0,a.length/n-1.00001);
 const x=u|0,y=v|0,i=x+y*n;
 return lerp(lerp(a[i],a[i+1],u-x),lerp(a[i+n],a[i+n+1],u-x),v-y)*.1;
}
function buildGeo(local,far,wood,pistes,station){
 const raw=decode(local,3001),alps=decode(far,961),canopy=new Uint8Array(wood);
 function at(x,z){
  const edge=Math.min(3000-Math.abs(x),2000-z,z+3000);
  if(edge>=320)return sample(raw,3001,(x+3000)*.5,(z+3000)*.5);
  const a=sample(alps,961,x*.02+480,z*.02+480);
  return edge<=0?a:lerp(a,sample(raw,3001,(x+3000)*.5,(z+3000)*.5),smooth(0,320,edge));
 }
 const height=(x,y)=>at(x-x0,y0-y);
 // Le MNH comprend aussi les toits. Les exclure avant de colorer la forêt.
 for(const b of [...station.buildings,...station.surfaces]){
  const X=b.footprint.map(v=>(v[0]-x0+3000)/5),Z=b.footprint.map(v=>(y0-v[1]+3000)/5);
  for(let i=Math.max(0,Math.floor(Math.min(...Z)));i<Math.min(1000,Math.ceil(Math.max(...Z)));i++)
   canopy.fill(0,1200*i+Math.max(0,Math.floor(Math.min(...X))),1200*i+Math.min(1200,Math.ceil(Math.max(...X))));
 }
 const runs=pistes.runs.map((r,i)=>{
  const raw=r.points.map(([x,y])=>[x-x0,y0-y]);
  let len=0;const dist=[0];
  for(let j=1;j<raw.length;j++)dist.push(len+=Math.hypot(raw[j][0]-raw[j-1][0],raw[j][1]-raw[j-1][1]));
  let k=1;const list=[],steps=Math.ceil(len/2);
  for(let j=0;j<=steps;j++){
   const d=j*len/steps;while(d>dist[k]&&k<raw.length-1)k++;
   let t=(d-dist[k-1])/(dist[k]-dist[k-1]||1);
   list.push([0,1].map(m=>lerp(raw[k-1][m],raw[k][m],t)));
  }
  // Filtre spatial de quelques mètres. Les deux extrémités restent sur les gares.
  let line=list;
  for(let n=0;n<3;n++)line=line.map((v,j)=>v.map((a,b)=>{
   const m=Math.min(steps-j,j,4);let sum=0;
   for(let h=-m;h<=m;h++)sum+=line[j+h][b];
   return sum/(2*m+1);
  }));
  let length=0,actual=0;
  const nodes=line.map(([x,z],j)=>{
   if(j){const d=Math.hypot(x-line[j-1][0],z-line[j-1][1]);length+=d;actual+=Math.hypot(d,at(x,z)-at(...line[j-1]))}
   return {x,z,d:length,h:at(x,z)};
  });
  const point=d=>{
   let a=0,b=nodes.length-1;
   while(b-a>1){let m=(a+b)>>1;if(nodes[m].d<d)a=m;else b=m}
   const l=nodes[a],u=nodes[b],f=(d-l.d)/(u.d-l.d||1);
   return [lerp(l.x,u.x,f),lerp(l.z,u.z,f)];
  };
  const frame=(d,u=0)=>{
   const [x,z]=point(d),a=point(d-6),b=point(d+6);
   const dx=b[0]-a[0],dz=b[1]-a[1],q=Math.hypot(dx,dz)||1;
   // Un virage très court ne doit pas faire repartir la carre intérieure en arrière.
   const cross=(x-a[0])*(b[1]-z)-(z-a[1])*(b[0]-x);
   const curvature=2*cross/Math.max(1,Math.hypot(x-a[0],z-a[1])*Math.hypot(b[0]-x,b[1]-z)*q);
   if(curvature*u>.3)u=(.3+.49*Math.tanh((curvature*u-.3)/.49))/curvature;
   return {x:x-dz/q*u,z:z+dx/q*u,dx:dx/q,dz:dz/q};
  };
  const alt=(d,u=0)=>{const a=frame(d,u);return at(a.x,a.z)};
  const start=Math.round(nodes[0].h),end=Math.round(nodes.at(-1).h);
  const width=r.width||({green:9,blue:11,red:11,black:11}[r.difficulty]||12);
   // Les couleurs viennent de PowPow ; une difficulté inconnue reste neutre.
   return {...r,difficulty:null,index:i,nodes,frame,alt,ends:pistes.lifts.flatMap(l=>[l.points[0],l.points.at(-1)]),start,end,drop:start-end,width,distance:length,length:Math.round(actual)};
 });
 const mask=new Uint8Array(1500*1250);
 function stamp(x,z,w,strength){
  const u=(x+3000)/4-.5,v=(z+3000)/4-.5,R=(w+6)/4;
  for(let a=Math.floor(v-R);a<=v+R;a++)for(let b=Math.floor(u-R);b<=u+R;b++){
   const t=Math.hypot(b-u,a-v)*4;
   if(t>w+6)continue;
   const i=a*1500+b;
   mask[i]=Math.max(mask[i],strength*(1-smooth(w-2,w+5,t)));
  }
 }
 for(const r of runs)for(const p of r.nodes)stamp(p.x,p.z,r.width,255);
 for(const l of pistes.lifts)for(let i=1;i<l.points.length;i++){
  const [a,b]=l.points[i-1],[x,y]=l.points[i],n=Math.ceil(Math.hypot(x-a,y-b)/3);
  for(let k=0;k<=n;k++)stamp(lerp(a,x,k/n)-x0,y0-lerp(b,y,k/n),5,135);
 }
 const field=(x,z)=>mask[Math.floor((x+3000)/4)+1500*Math.floor((z+3000)/4)]||0;
 return {raw,runs,lifts:pistes.lifts,station,x0,y0,at,height,canopy,mask,field};
}
const C=window.Course={clamp,smooth,center:()=>0,isIce:()=>0,free:false,
 select(r){
  this.run=r;
  const nearLift=p=>r.ends.some(v=>Math.hypot(v[0]-p[0],v[1]-p[1])<10);
  // Les axes cartographiques se rejoignent sur les poulies. La ligne de départ
  // et la banderole d'arrivée restent sur la neige à l'extérieur des quais.
  this.start=nearLift(r.points[0])?12:0;
  this.length=r.distance-(nearLift(r.points.at(-1))?14:3);
  this.height=(u,d)=>r.alt(d,u);
  this.width=d=>r.width+1.25;
  this.lips=[];this.gates=[];
  let next=36;
  for(let d=20;d<this.length-40;d+=7){
   const bend=(r.alt(d-9)+r.alt(d+9)-2*r.alt(d));
   if(bend<-.95 && d>next){this.lips.push({d,w:8,x:0,h:1.75});next=d+105}
  }
  const spacing=clamp(this.length/9,42,99);
  for(let d=this.start+spacing*.72;d<this.length-19;d+=spacing){
   this.gates.push({d,x:Math.sin(this.gates.length*2.52+1.07)*r.width*.43,w:Math.min(4.5,r.width*.34)});
  }
 }};
window.buildGeo=buildGeo;
})();
