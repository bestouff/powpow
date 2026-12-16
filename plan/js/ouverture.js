/* État d'ouverture et difficultés, lus sur le site d'AG'HIL (powpow).
   L'API renvoie [{name, type, status, difficulty: 'green'|'blue'|'red'|'black'|null}].
   Les noms sont rapprochés sans accents ni majuscules : « École » = « Ecole ».
   « L'Enversin » (apostrophe droite, dans la base) = « L’Enversin » (dans le jeu).
   Une piste absente de l'API n'a pas de statut et n'affiche pas de point. */
(()=>{
'use strict';
const COLORS={open:'#1fa34a',partial:'#f39200',closed:'#d7263d'};
const DIFFICULTIES=new Set(['green','blue','red','black']);
const LABELS={
 run:{open:'Ouverte',partial:'Partiellement ouverte',closed:'Fermée'},
 lift:{open:'Ouvert',partial:'Partiellement ouvert',closed:'Fermé'}
};
const key=name=>String(name??'').normalize('NFD').replace(/[̀-ͯ]/g,'')
 .replace(/[’']/g,' ').toLowerCase().replace(/\s+/g,' ').trim();

function source(){
 const q=new URLSearchParams(location.search).get('statut');
 if(q)return q;
 if(window.HILAIRE_STATUS_URL)return window.HILAIRE_STATUS_URL;
 // Le jeu vit sous /plan/ sur le site d'AG'HIL : l'API est à côté, préfixe de proxy compris.
 return new URL('../api/equipments',location.href).href;
}

window.Ouverture={
 COLORS,
 color:s=>COLORS[s]||null,
 label:(s,kind='run')=>LABELS[kind][s]||'',
 // Point HTML pour les listes et les fiches.
 dot(s,kind='run'){
  if(!COLORS[s])return '';
  const text=LABELS[kind][s];
  return '<i class="cl-status cl-status-'+s+'" role="img" aria-label="'+text+'" title="'+text+'"></i>';
 },
 start(geo,onChange,every=120000){
  const url=source();
  let last='';
  async function poll(){
   try{
    const r=await fetch(url,{cache:'no-store',credentials:'same-origin'});
    if(!r.ok)throw Error(r.status);
    const list=await r.json();
    const slopes=new Map(),tows=new Map();
    for(const e of Array.isArray(list)?list:[]){
     if(!COLORS[e?.status])continue;
      if(e.type==='ski-tow')tows.set(key(e.name),e);
      else if(e.type==='ski-slope')slopes.set(key(e.name),e);
     }
     for(const run of geo.runs){
      const equipment=slopes.get(key(run.name));
      run.status=equipment?.status||null;
      run.difficulty=DIFFICULTIES.has(equipment?.difficulty)?equipment.difficulty:null;
     }
     for(const lift of geo.lifts)lift.status=tows.get(key(lift.name))?.status||null;
     const now=JSON.stringify([geo.runs.map(r=>[r.status,r.difficulty]),geo.lifts.map(l=>l.status)]);
    if(now!==last){last=now;onChange?.()}
   }catch(err){
    // Sans API (jeu ouvert hors du site d'AG'HIL), le plan reste sans points.
    console.info('Ouverture indisponible :',url,err.message||err);
   }
  }
  poll();
  const timer=setInterval(()=>{if(!document.hidden)poll()},every);
  document.addEventListener('visibilitychange',()=>{if(!document.hidden)poll()});
  return {poll,stop(){clearInterval(timer)}};
 }
};
})();
