(async()=>{
'use strict';
const status=document.querySelector('#status'),meter=document.querySelector('#load');
const step=()=>meter.value++;
let ui;
try{
 async function load(name,compressed){
  const r=await fetch('assets/'+name);
  if(!r.ok)throw Error('Fichier indisponible · '+name);
  const a=compressed?await new Response(r.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer():await r.json();step();return a;
 }
 const images={},spec=['powder','snow','granite','ridge','savoie','horizon','vallee'];
 const all=await Promise.all([load('hilaire.gz',true),load('chartreuse.gz',true),load('bois.gz',true),load('pistes.json'),load('station.json'),...spec.map(async n=>{
  const im=images[n]=new Image();im.src='assets/'+n+(n==='vallee'?'.jpg':'.webp');await im.decode();step();
 }),document.fonts.load('700 18px "Barlow Condensed"'),document.fonts.load('700 14px "DM Sans"')]);
 const geo=buildGeo(...all);step();
 status.textContent='On ouvre les pistes…';
 await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
 let p=null,sky='day',mode='map',acc=0,last=0,released=false,selected=-1;
 const keys=new Set(),C=Course,S=window.HilaireSound,A=Glisse,prev={},sample={},dt=1/120;
 const bindings={up:['KeyW','KeyZ'],down:['KeyS'],left:['KeyA','KeyQ'],right:['KeyD'],jump:['Space'],boost:['ShiftLeft','ShiftRight'],spinL:['ArrowLeft'],spinR:['ArrowRight'],indy:['ArrowUp'],method:['ArrowDown']};
 const controlSet=new Set(Object.values(bindings).flat());
 function clear(){keys.clear();released=false;acc=0;last=0}
 function reset(q=0){
  clear();p=A.spawn(C.start+q*(C.length-C.start));if(!q){p.speed=13;p.pitch=Math.atan2(C.run.alt(p.d-4)-C.run.alt(p.d+10),14);}p.flow=.38;A.capture(prev,p);view.start();
 }
 let tour=null;
 for(const l of geo.lifts){
  const upper=l.points.at(-1);
  l.low=Math.round(geo.height(...l.points[0]));
  l.high=Math.round(geo.height(...upper));
  l.near=geo.runs.map(r=>[r.index,Math.hypot(r.points[0][0]-upper[0],r.points[0][1]-upper[1])])
   .filter(a=>a[1]<=125).sort((a,b)=>a[1]-b[1]).slice(0,4).map(a=>a[0]);
 }
 const api={places:[...Object.keys(geo.station.places),'Sommet du Sauzet'],runs:geo.runs,lifts:geo.lifts,selected,handlesEscape:true,
  select(i){selected=i;view.map.track(i)},pick(i){selected=i;ui.select(i)},
  focusLift(i){ui?.focusLift(i)},lift(i){view.map.selectLift(i)},
  tour(i){
   const route=geo.lifts[i],a=route.points[0],b=route.points.at(-1),length=Math.hypot(b[0]-a[0],b[1]-a[1]);
   tour={a,b,length,q:0,seconds:Math.max(7,Math.min(31,length/38)),route};mode='tour';ui.tour(i);
  },
  leave(i){tour=null;mode='map';ui.menu();if(i!=null){api.pick(i);view.map.track(i)}},
  flight(){view.map.reset();api.sector('Vol libre');view.air.start()},
  place:null,sector(name){
   if(api.place!==name){api.place=name;ui?.showPlace()}
  },village(name){view.map.village(name)},resetView(){view.map.reset()},
  play(i){
   selected=i;C.select(geo.runs[i]);reset();mode='ride';ui.ride(i);
  },
  pause(on){
   if(mode!=='ride'&&mode!=='pause')return;
   clear();mode=on?'pause':'ride';ui.pause(on);
  },
  home(){mode='map';p=null;clear();ui.menu()},
  key(code,down){
   if(mode!=='ride'||!controlSet.has(code))return;
   if(down)keys.add(code);
   else{if(code==='Space'&&keys.has(code))released=true;keys.delete(code)}
  },
  airMove(code){view.air.move(code)},
  weather(id){sky=id}
 };
 const view=buildView(geo,images,api);step();
 ui=mountHilaire(document.getElementById('ui'),api);
 window.Ouverture?.start(geo,()=>ui.refresh());
 const touch=window.HilaireTouch?.mount(api);
 function tick(k){
  A.capture(prev,p);k.released=released;released=false;A.tick(p,k,dt);
  for(const name of p.events)S?.effect(name);
  p.events.length=0;
 }
 function hud(){
  const tip=p.flight?(p.trick||'En vol'):p.until>p.time?p.notice+'  '+p.detail:p.tip;
  ui.hud({speed:Math.round(p.speed*3.6),remaining:Math.round(C.run.length*(C.length-p.d)/C.run.distance),time:p.time,score:p.score,altitude:Math.round(p.y),
   gates:p.gates,gateTotal:C.gates.length,trick:tip,boost:p.flow,charge:p.charge,progress:(p.d-C.start)/(C.length-C.start),boosting:p.boost>.44});
 }
 function render(t){
  const s=last?Math.min(.11,(t-last)/1000):1/60;last=t;
  if(mode==='ride'){
   acc+=s;
   const control=A.controls(a=>bindings[a]?.some(k=>keys.has(k)));
   while(acc>=dt&&!p.done){tick(control);acc-=dt}
   const shown=A.sample(prev,p,Math.min(1,acc/dt),sample);
   S?.glide(Math.min(1,p.speed/39),!!p.flight);
   view.draw(shown,sky,s);hud();
   if(p.done){
    mode='result';clear();
    ui.finish({time:p.time,peak:Math.round(p.peak*3.6),score:p.score,tricks:p.jumps,bestTrick:p.bestTrick});
   }
  }else if(mode==='map')view.draw(null,sky,s);
  else if(mode==='tour'){
   tour.q=Math.min(1,tour.q+s/tour.seconds);
   const bar=document.querySelector('.cl-tour progress');if(bar)bar.value=tour.q;
   view.draw(null,sky,s,tour);
  }
  touch?.sync(mode);
  requestAnimationFrame(render);
 }
 addEventListener('keydown',e=>{
  if(e.ctrlKey||e.altKey||e.metaKey||e.defaultPrevented)return;
  const code=e.code;
  if(code==='Escape'&&!e.repeat){
   if(mode==='tour')api.leave();
   else if(mode==='result')api.home();
   else if(mode==='map')api.resetView();
   else api.pause(mode==='ride');
   return;
  }
  if(api.place==='Vol libre'&&code.startsWith('Arrow')){view.air.move(code);e.preventDefault();return}
  if(mode!=='ride')return;
  if(!e.repeat){
   if(code==='KeyR')api.play(selected);
   if(code==='KeyB')view.change();
   if(code==='KeyH')ui.toggleHud();
  }
  if(controlSet.has(code)){e.preventDefault();keys.add(code)}
 });
 addEventListener('keyup',e=>{
  if(mode==='ride'&&e.code==='Space'&&keys.has(e.code))released=true;
  keys.delete(e.code);
 });
 addEventListener('blur',()=>{if(mode==='ride')api.pause(true)});
 document.addEventListener('visibilitychange',()=>{if(document.hidden&&mode==='ride')api.pause(true)});
 if(location.search.includes('qa'))window.probe={api,geo,ui,view,get player(){return p},get mode(){return mode},
  seek(q){reset(Math.max(0,Math.min(q,.999)));view.draw(p,sky,.05);hud()},
  step(n,k={}){for(let i=0;i<n&&!p.done;i++)tick(k);view.draw(p,sky,.016);hud()}};
 view.draw(null,sky,.016);step();document.querySelector('#boot').remove();
 requestAnimationFrame(render);
}catch(err){
 console.error(err);
 status.textContent='Chargement interrompu. '+(err.message||'Vérifie WebGL 2 et recharge la page.');
 meter.remove();
}
})();
