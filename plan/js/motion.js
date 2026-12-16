(()=>{
 const {abs,PI,sin,cos,min,max,exp,atan2}=Math;
 const C=Course,{smooth,clamp}=C;
 const height=(x,d)=>C.height(x,d),center=d=>C.center(d),width=d=>C.width(d);
 const loadTime=.76;
 const slope=(d,u,r=3)=>{
  const x=center(d)+u;
  return atan2(height(C.free?x:center(d-r)+u,d-r)-height(C.free?x:center(d+r)+u,d+r),2*r);
 };
 function spawn(d=0,u=0){
  const x=center(d)+u,y=height(x,d);
  return {x,u,y,ground:y,d,roll:0,turn:0,time:0,speed:d>0?25:14,peak:0,score:0,chain:0,flow:0,boost:0,
   vx:0,tuck:0,lean:0,air:0,grab:0,method:0,landing:0,bank:0,pitch:slope(d,u),phase:0,flight:null,
   gates:0,jumps:0,falls:0,best:0,bestTrick:'',bestChain:0,comboUntil:0,tip:'',notice:'',until:0,
   charge:0,spinChoice:0,charging:false,maxAir:0,maxHeight:0,airtime:0,lift:0,last:-100,delay:0,done:false,events:[],reverse:0,delta:0,history:[]};
 }
 function notice(p,label,detail,seconds=1.65){
  p.notice=label;p.detail=detail;p.until=p.time+seconds;
 }
 // Le relâchement est mémorisé par le clavier, y compris entre deux images.
 function launch(p,lip){
  const power=smooth(0,1,p.charge),advance=lip?lip.d-p.d:99;
  const edge=lip?smooth(-5,-1,advance)*(1-smooth(5,15,advance)):0;
  const speed=smooth(9,30,p.speed);
  const kick=edge*(.55+.45*speed)*(.39+.61*power)*(.61+(lip?.h||0)*.375);
  // À proximité de l’arrivée, garder la réception dans la zone skiable.
  const forward=p.speed*(.25+.75*cos(clamp(slope(p.d,p.u,7),-.8,1.06)));
  const duration=min(.62+power*(.81+.34*speed)+kick*(C.free?.73:1),(C.length+3-p.d)/forward);
  if(duration<.3){p.spinChoice=0;p.charge=0;p.charging=false;return}
  // Calculer une impulsion initiale dans le plan de la pente, puis intégrer
  // le vol sans recaler la hauteur sur la neige à chaque changement de cap.
  const projected=t=>{
   const d=p.d+forward*t,u=p.u+p.vx*.6*(1-exp(-t*1.6));
   return height((C.free?center(p.d):center(d))+u,d);
  };
  const dy=projected(duration)-p.ground;
  let g=11.8;
  // La courbure du terrain impose parfois un arc plus tendu. Vérifier également
  // la lèvre exacte entre deux échantillons, même sur une petite impulsion.
  function clear(t){
   if(t<=0||t>=duration)return;
   const q=t/duration;
   const minArc=projected(t)-p.ground-q*dy;
   g=min(24,max(g,2*minArc/(t*(duration-t))+3.8));
  }
  for(let i=1;i<32;i++)clear(i*duration/32);
  clear(advance/forward);
  const vy=dy/duration+.5*g*duration,elapsed=duration;
  p.flight={forward,start:p.d,duration:elapsed,elapsed:0,orig:p.ground,vy,g,spin:p.spinChoice&&duration>.54?1:0,spinAt:0,flip:0,held:0,grip:0,method:0,dir:p.spinChoice||0,launch:edge>0,power};
  p.spinChoice=0;p.charge=0;p.charging=false;p.events.push('jump');p.jumps++;p.trick='';
 }
 function tick(p,k,dt){
  if(p.done)return;
  const {lips,gates,length,free}=C;
  p.time+=dt;
  const follow=h=>1-exp(-h*dt),turn=(k.right?1:0)-(k.left?1:0),brake=k.down&&!p.flight,active=p.delay<p.time;
  p.lean+=(turn*(active?1:0)-p.lean)*follow(7.5);
  p.tuck+=((k.up?.4:brake?.29:.08)-p.tuck)*follow(7.2);
  if(p.comboUntil<p.time)p.chain=0;
  let thrust=!p.flight&&!k.jump&&!k.released&&!k.flip&&k.boost&&active&&!brake&&p.flow>(p.boost>.45?0:.045);
  if(thrust&&p.boost<.01)p.events.push('boost');
  p.flow=max(0,p.flow-(thrust?.24:0)*dt);p.boost+=((thrust?1:0)-p.boost)*follow(12);
  const a=slope(p.d,p.u,5);
  // Le poids relance la planche dans un mur, l’élan survit au replat.
  const downhill=sin(clamp(a,-.2,1.05));
  const line=free?C.lineAt(p.d,p.u):0;
  const fast=line&&line!==C.face.split[6];
  const target=active?clamp(9.3+(fast?4.6:0)+downhill*36+(k.up?5.6:0)-abs(p.lean)*4.6+(thrust?12.5:0)-(brake?26:0),7,49):9;
  if(!p.flight)p.speed+=(target-p.speed)*follow(!active||brake?2.7:thrust?1.95:target>p.speed?1.05:.56+abs(p.lean)*.5);
  const last=p.d;
  const ice=C.isIce?.(p.x,p.d);
  const steer=p.lean*(free?9+p.speed*.54:4.2+p.speed*.29);
  const boundary=width(p.d)-1.9,normal=Math.sign(p.u);
  const edge=smooth(boundary-(free?24:5),boundary,abs(p.u));
  if(p.flight)p.vx+=(steer*.32-p.vx)*follow(1.63);
  else {
   const gravity=sin(p.bank)*(free?7.3:3);
   const centering=free?0:p.u*(turn?.007:.043);
   p.vx+=(steer-centering-gravity-p.vx)*follow((free?4.8:5.3)-2.85*(ice||0));
  }
  // Le talus extérieur courbe la trace, sans barrière invisible ni recentrage en poudreuse.
  if(p.assist&&!p.flight&&!turn&&!free){
   const goal=gates.find(g=>g.d>p.d&&g.d-p.d<55);
   if(goal&&abs(goal.x-p.u)<7)p.vx+=clamp((goal.x-p.u)*3,-11,11)*dt;
  }
  // En cas de choc, glisser autour du bloc pendant la perte de vitesse.
  if(p.deflect&&p.delay>p.time)p.vx+=(p.deflect*smooth(0,.27,p.delay-p.time)-p.vx)*follow(29);
  p.vx-=edge*normal*(free?204:116)*dt;
  // La distance au sol est plus longue que sa projection horizontale.
  // Une fois lancé, le vol conserve sa vitesse de départ.
  const projected=p.flight?.forward??p.speed*(.25+.75*cos(clamp(a,-.8,1.06)));
  // En traversée, une part de la vitesse sert à franchir la pente latéralement.
  const forward=free&&!p.flight?projected*Math.sqrt(1-.68*clamp(abs(p.vx)/max(p.speed,14),0,.87)**2):projected;
  p.d+=forward*dt;
  const bound=width(p.d)-1.8;
  p.u=clamp((free?p.x-center(p.d):p.u)+p.vx*dt,-bound,bound);
  p.x=center(p.d)+p.u;
  p.peak=max(p.peak,p.speed);
  p.ground=height(p.x,p.d);
  p.bank=atan2(height(p.x+.5,p.d)-height(p.x-.5,p.d),1);
  p.delta=free?0:(center(p.d+4)-center(p.d-4))*.125;
  p.landing*=exp(-dt*5.7);
  const lip=lips.find(l=>l.d>p.d-4.8&&abs(p.u-l.x)<l.w+1);
  const nextLip=lips.find(l=>l.d>p.d);
  const at=lip?lip.d-p.d:Infinity;
  if(!p.flight&&active){
   // Un appui pendant la charge est un choix, même si la touche est
   // relâchée avant le saut. Les deux sens ensemble effacent le choix.
   if(k.jump||p.charging||k.released){
    if(k.cancelSpin)p.spinChoice=0;
    else if(k.spin)p.spinChoice=k.spinDir;
   }else p.spinChoice=0;
   if(k.jump){p.charge=min(1,p.charge+dt/loadTime);p.charging=true}
   if(!k.jump&&(p.charging||k.released)){p.y=p.ground;launch(p,lip)}
  }
  if(p.flight){
   const f=p.flight;
   if(f.start!==p.d)f.elapsed+=dt;
   const t=p.phase=clamp(f.elapsed/f.duration,0,1),left=f.duration-f.elapsed;
   // Le temps de vol disponible borne les rotations. Une figure engagée se pose en entier.
   if(k.spin&&left>.54&&!f.spin){f.spin=1;f.spinAt=t;f.dir=k.spinDir}
   if(k.spin&&k.spinDir===f.dir)f.held+=dt;
   else f.held=0;
   if(f.held>.4&&left>1.45&&f.spin===1){f.spin=2;f.bonusAt=t}
   if(k.flip&&left>.78&&t<.58&&!f.flip){f.flip=k.front?-1:1;f.flipAt=t}
   const ease=u=>.5-.5*cos(PI*clamp(u,0,1));
   const phase=clamp((t-(f.spinAt||0))/(.97-(f.spinAt||0)),0,1);
   const rot=f.spin?ease(phase):0;
   const bonus=f.spin>1?ease((t-f.bonusAt)/(.97-f.bonusAt)):0;
   p.turn=2*PI*f.dir*(rot+bonus);
   p.roll=2*PI*f.flip*ease((t-(f.flipAt||0))/(.98-(f.flipAt||0)));
   if(k.grab){f.grip+=dt;if(k.method)f.method+=dt}
   p.grab+=((k.grab?1:0)-p.grab)*follow(12);p.method+=((k.method?1:0)-p.method)*follow(10);
   p.air=smooth(0,.15,t)*(1-smooth(.82,1,t));
   p.y=f.orig+f.vy*f.elapsed-.5*f.g*f.elapsed**2;
   if(f.elapsed<=.07)p.y=max(p.ground,p.y);
   p.lift=max(0,p.y-p.ground);p.maxHeight=max(p.maxHeight,p.lift);
   p.maxAir=max(p.maxAir,f.elapsed);p.airtime+=dt;
   p.pitch=p.pitch+(clamp(.65*(2*t-1),-.28,.65)-p.pitch)*follow(5.8);
   if(t>.77)p.pitch+=(a-p.pitch)*follow(8);
   p.trick=[f.flip<0?'Frontflip':f.flip?'Backflip':'',f.spin?f.spin*360+'° '+(f.dir<0?'gauche':'droite'):'',f.method>.12?'Method':f.grip>.12?'Indy':''].filter(Boolean).join(' + ');
   if((f.elapsed>.07&&p.y<=p.ground)||f.elapsed>6){
    const value=(f.spin*185+(f.flip?360:0)+(f.method>.12?155:f.grip>.12?105:0));
    if(value&&t>.88){
     p.chain++;p.bestChain=max(p.bestChain,p.chain);p.comboUntil=p.time+12.5;
     const pts= Math.round(value*(1+min(4,p.chain-1)*.25));p.score+=pts;
     p.flow=min(1,p.flow+.15+pts*.00076);
     p.events.push('trick');notice(p,p.trick,'+'+pts+' pts'+(p.chain>1?'   /   Série ×'+p.chain:''));
     if(pts>p.best){p.best=pts;p.bestTrick=p.trick}
    }
    p.events.push('land');p.y=p.ground;p.lift=0;p.landing=clamp(.24+f.elapsed*.28,0,1);
    p.flight=null;p.phase=p.turn=p.roll=p.air=p.method=p.grab=0;
   }
  }else{
   p.pitch+=(a-p.pitch)*follow(16);p.y=p.ground;
  }
  if(active&&p.hitTree){
   const push=p.hitTree(p.x,p.d,p.lift);
   if(push){
    p.deflect=push*11;p.speed=max(7,p.speed*.54);p.delay=p.time+.72;
    p.falls++;p.events.push('crash');p.spinChoice=0;p.charging=false;p.charge=0;
   }
  }
  for(const g of gates)if(last<g.d&&p.d>=g.d&&abs(p.u-g.x)<(g.w||3.8)){
   p.gates++;p.score+=120;p.flow=min(1,p.flow+.12);p.events.push('gate');
   if(p.until<p.time)notice(p,'Porte '+p.gates,'+120 pts',.82);
  }
  const next=gates.find(g=>g.d>p.d+1);
  p.tip=free?'':p.flight?(p.trick||'En vol'):
   p.charging?(at<7?'Relâche !':p.charge>=1?'Prêt à sauter':'Maintiens Espace'):
   at<56?(at>9?'Maintiens Espace':'Saut bref  ·  Espace'):
   nextLip&&nextLip.d-p.d<55?(p.u<nextLip.x?'Appel à droite  ›':'‹  Appel à gauche'):
   next&&next.d-p.d<83?(abs(next.x-p.u)<(next.w||3.8)?'Dans l’axe':next.x<p.u?'‹  Porte à gauche':'Porte à droite  ›'):'';
  if(p.d>=length&&!p.flight){p.done=true;p.events.push('confirm')}
 }
 function controls(input){
  const front=input('indy'),back=input('method'),shift=input('boost');
  const dir=Number(!!input('spinR'))-Number(!!input('spinL'));
  return {left:input('left'),right:input('right'),up:input('up'),down:input('down'),
   jump:input('jump'),boost:shift,action:input('action'),reset:input('reset'),
   spin:!!dir,spinDir:dir,cancelSpin:!!(input("spinL")&&input("spinR")),grab:!shift&&(front||back),method:!shift&&back,
   flip:shift&&(front||back),front:front};
 }
 // Le joueur, le décor animé et la perche partagent la même date de rendu.
 // Seule la simulation à 120 Hz décide des contacts et des points.
 const channels='time d u x y ground speed vx delta lean bank pitch tuck boost charge landing phase turn roll air grab method lift'.split(' ');
 function capture(prev,p){
  for(const key of channels)prev[key]=p[key];
  prev.flight=p.flight;
 }
 function sample(prev,p,alpha,out){
  Object.assign(out,p);
  for(const key of channels)out[key]=prev[key]+(p[key]-prev[key])*alpha;
  if(prev.flight&&!p.flight){
   // À la réception 2π redevient zéro. Ne jamais rembobiner une figure.
   out.turn=prev.turn;out.roll=prev.roll;out.phase=prev.phase;
   out.flight=prev.flight;
  }
  return out;
 }
 window.Glisse={spawn,tick,controls,capture,sample};
})();
