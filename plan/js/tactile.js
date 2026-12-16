/* Commandes tactiles de la descente. Elles simulent les touches du clavier,
   le moteur de glisse ne voit donc aucune différence.
   Gauche : pouce à glisser (gauche/droite pour tourner, haut pour accélérer, bas pour freiner).
   Droite : Saut (maintenir puis relâcher), Élan, rotations et grabs. Élan + Indy/Method = flips. */
(()=>{
'use strict';
const coarse=()=>matchMedia('(pointer: coarse)').matches||navigator.maxTouchPoints>0;
const ICON={
 spinL:'<svg viewBox="0 0 24 24"><path d="M4 12a8 8 0 1 0 2.4-5.7M4 4v5h5"/></svg>',
 spinR:'<svg viewBox="0 0 24 24"><path d="M20 12a8 8 0 1 1-2.4-5.7M20 4v5h-5"/></svg>'
};

window.HilaireTouch={
 get active(){return this.used||coarse()},
 used:false,
 mount(api){
  const self=this;
  addEventListener('pointerdown',e=>{if(e.pointerType==='touch')self.used=true},{capture:true});
  const pad=document.createElement('div');
  pad.className='tp';pad.hidden=true;
  pad.innerHTML='<div class="tp-zone" aria-hidden="true"><div class="tp-ring"><div class="tp-knob"></div></div>'
   +'<span class="tp-hint">Glisse ton pouce pour piloter</span></div>'
   +'<div class="tp-buttons">'
   +'<button type="button" class="tp-btn tp-trick" data-code="ArrowLeft" aria-label="Rotation à gauche">'+ICON.spinL+'</button>'
   +'<button type="button" class="tp-btn tp-trick" data-code="ArrowUp">Indy</button>'
   +'<button type="button" class="tp-btn tp-trick" data-code="ArrowRight" aria-label="Rotation à droite">'+ICON.spinR+'</button>'
   +'<button type="button" class="tp-btn tp-boost" data-code="ShiftLeft">Élan</button>'
   +'<button type="button" class="tp-btn tp-trick" data-code="ArrowDown">Method</button>'
   +'<button type="button" class="tp-btn tp-jump" data-code="Space">Saut</button>'
   +'</div>';
  document.body.append(pad);

  // Boutons : chaque doigt garde sa touche jusqu'au relâchement.
  const held=new Map();
  function down(btn,e){
   e.preventDefault();try{btn.setPointerCapture(e.pointerId)}catch{}
   held.set(e.pointerId,btn);btn.classList.add('on');api.key(btn.dataset.code,true);
   navigator.vibrate?.(8);
  }
  function up(e){
   const btn=held.get(e.pointerId);if(!btn)return;
   held.delete(e.pointerId);
   if(![...held.values()].includes(btn)){btn.classList.remove('on');api.key(btn.dataset.code,false)}
  }
  for(const btn of pad.querySelectorAll('.tp-btn')){
   btn.addEventListener('pointerdown',e=>down(btn,e));
   btn.addEventListener('contextmenu',e=>e.preventDefault());
  }

  // Pouce : un joystick qui apparaît là où le doigt se pose.
  const zone=pad.querySelector('.tp-zone'),ring=pad.querySelector('.tp-ring'),knob=pad.querySelector('.tp-knob');
  let stick=null;const dirs={left:'KeyA',right:'KeyD',up:'KeyW',down:'KeyS'},on={};
  function set(name,value){if(!!on[name]!==value){on[name]=value;api.key(dirs[name],value)}}
  function steer(dx,dy){
   const max=54,len=Math.hypot(dx,dy),k=len>max?max/len:1;
   knob.style.transform='translate('+dx*k+'px,'+dy*k+'px)';
   set('left',dx<-14);set('right',dx>14);set('up',dy<-30);set('down',dy>30);
  }
  zone.addEventListener('pointerdown',e=>{
   if(stick)return;e.preventDefault();try{zone.setPointerCapture(e.pointerId)}catch{}
   const r=zone.getBoundingClientRect();
   stick={id:e.pointerId,x:e.clientX,y:e.clientY};
   ring.style.left=(e.clientX-r.left)+'px';ring.style.top=(e.clientY-r.top)+'px';
   pad.classList.add('steering');steer(0,0);
  });
  zone.addEventListener('pointermove',e=>{if(stick&&e.pointerId===stick.id)steer(e.clientX-stick.x,e.clientY-stick.y)});
  function endStick(e){
   if(e&&stick&&e.pointerId!==stick.id)return;
   stick=null;pad.classList.remove('steering');knob.style.transform='';
   for(const n in dirs)set(n,false);
  }
  for(const t of ['pointerup','pointercancel','lostpointercapture'])zone.addEventListener(t,endStick);
  for(const t of ['pointerup','pointercancel'])addEventListener(t,up,true);

  function releaseAll(){
   endStick();
   for(const [id,btn] of held){btn.classList.remove('on');api.key(btn.dataset.code,false);held.delete(id)}
  }
  let shown=false;
  return {
   sync(mode){
    const show=mode==='ride'&&self.active;
    if(show===shown)return;
    shown=show;pad.hidden=!show;document.body.classList.toggle('tp-on',show);
    if(!show)releaseAll();
   }
  };
 }
};
})();
