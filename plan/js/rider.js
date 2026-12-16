/* Forfait Illimité — Julien. Sculptures textiles, planche et pose au contact. */
(function (window) {
  'use strict';
  const TAU = Math.PI * 2;
  const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
  const mix = (a, b, t) => a + (b - a) * t;
  const react = (speed, dt) => 1 - Math.exp(-speed * dt);
  function smooth(a, b, x) {
    const t = clamp((x - a) / (b - a), 0, 1);
    return t * t * (3 - 2 * t);
  }
  function clothMaterial(T) {
    const textile = new T.MeshStandardMaterial({vertexColors:true, roughness:.84});
    textile.onBeforeCompile = shader => {
      shader.vertexShader = 'varying vec3 clothPoint;\n' + shader.vertexShader.replace(
        '#include <begin_vertex>', '#include <begin_vertex>\n clothPoint = position;');
      shader.fragmentShader = 'varying vec3 clothPoint;\n' + shader.fragmentShader.replace(
        '#include <color_fragment>',
        `#include <color_fragment>
         vec3 weaveCoord = vec3(clothPoint.x*1.41+clothPoint.z*.62,clothPoint.y,clothPoint.z-clothPoint.x) * 950.0;
         vec3 weaveAmplitude = clamp(1.0-fwidth(weaveCoord)*.24,vec3(0.0),vec3(1.0));
         vec3 weave = sin(weaveCoord)*weaveAmplitude;
         float ripStop = sin(clothPoint.y*88.0+clothPoint.x*128.0)*sin(clothPoint.z*135.0-clothPoint.y*116.0);
         float creases = sin(clothPoint.y*79.0 + sin(clothPoint.x*19.0-clothPoint.z*13.0)*2.67);
         float mottle = sin(clothPoint.x*73.0+clothPoint.z*53.0) * sin(clothPoint.y*41.0+clothPoint.z*83.0);
         diffuseColor.rgb *= 1.0+.034*dot(weave,vec3(1.0))-.1*pow(.5+.5*ripStop,8.0)
           -.047*pow(.5+.5*creases,7.0)+.026*mottle;
        `);
    };
    return textile;
  }

  function boardPrint(T, sole) {
    const canvas = document.createElement('canvas');
    const width = canvas.width = 1536;
    const height = canvas.height = 320;
    const paint = canvas.getContext('2d');
    paint.fillStyle = sole ? '#152c3b' : '#dbd7c4';
    paint.fillRect(0,0,width,height);
    const contour = n => {
      paint.beginPath();
      for(let x=0;x<=width;x+=3) {
        const f=x/width;
        const wave = Math.sin(f*14-.1*n)+.5*Math.sin(f*26-.23*n)+.19*Math.sin(f*58+n*.24);
        const y = 31+n*8 + wave*(32+n*.63);
        paint.lineTo(x,y);
      }
    };
    for(let n=-17;n<51;n++){
      contour(n);
      paint.lineWidth=n%4===0 ? 2.3 : 1.1;
      paint.strokeStyle=sole ? '#85a5a558' : '#2356625f';
      paint.stroke();
    }
    const panels=sole ? [['#cc4538',0,410],['#bd953f',1327,1536]] :
      [['#aa432f',0,253],['#20535b',1050,1536]];
    for(const [color,x0,x1] of panels) {
      paint.fillStyle=color;
      paint.beginPath();
      paint.moveTo(x0-120,0);
      paint.lineTo(x1,0);
      paint.lineTo(x1+142,height);
      paint.lineTo(x0,height);
      paint.fill();
      paint.save();
      paint.clip();
      for(let n=-17;n<51;n++){
        contour(n);
        paint.strokeStyle='#e2d9bf60';paint.lineWidth=1.35;paint.stroke();
      }
      paint.restore();
    }
    function word(label,x,y,px,color,face='Georgia'){
      paint.textAlign='center';paint.fillStyle=color;paint.font='900 '+px+'px '+face;
      paint.fillText(label,x,y);
    }
    if(sole){
      paint.lineWidth=5;paint.strokeStyle='#e8ddce80';
      paint.strokeRect(438,59,861,192);
      word('ST-HILAIRE',869,183,120,'#efe5cf');
      word('CHARTREUSE  /  175',869,219,24,'#ede5d7','sans-serif');
    }else{
      word('ST-HILAIRE',1246,159,61,'#f1e7d3');
      word('FREERIDE    /    175',1246,196,20,'#f1e7d3','sans-serif');
      word('JB',126,168,74,'#f5e1c4','sans-serif');
    }
    const print = new T.CanvasTexture(canvas);
    print.colorSpace=T.SRGBColorSpace;
    print.anisotropy=8;
    return print;
  }

  function makeBoard(T, parent) {
    const profile=[[-.875,.0002],[-.872,.037],[-.858,.084],[-.834,.12],[-.798,.143],
      [-.752,.15],[-.672,.151],[-.534,.144],[-.347,.134],[-.17,.127],[0,.126],
      [.17,.132],[.347,.144],[.492,.156],[.632,.165],[.735,.167],
      [.795,.16],[.837,.14],[.862,.104],[.875,.057],[.879,.0002]];
    const count=profile.length;
    const kickAt=.58;
    const rise=x=>Math.abs(x)>kickAt ? (Math.abs(x)-kickAt)**2*(x>0?1.34:.98) : .014*(1-(x/kickAt)**2);
    function surface(high) {
      const pos=[],uv=[],faces=[];
      for(let i=0;i<count;i++){
        const [x,w]=profile[i];
        for(const z of [-w,w]){
          pos.push(x,rise(x)+(high?.031:0),z);
          uv.push((x+.88)/1.76,.5+z/(high?-.336:.336));
        }
        const n=i*2;
        if(i)faces.push(...(high ? [n-2,n-1,n,n-1,n+1,n] : [n-2,n,n-1,n-1,n,n+1]));
      }
      const geometry=new T.BufferGeometry();
      geometry.setAttribute('position',new T.Float32BufferAttribute(pos,3));
      geometry.setAttribute('uv',new T.Float32BufferAttribute(uv,2));
      geometry.setIndex(faces);geometry.computeVertexNormals();
      const mesh=new T.Mesh(geometry,new T.MeshPhysicalMaterial({
        map:boardPrint(T,!high),roughness:high?.33:.55,clearcoat:high?.53:.08,clearcoatRoughness:.34
      }));
      mesh.name=high?'Sérigraphie du pont':'Semelle graphitée';
      parent.add(mesh);
      return geometry;
    }
    const deck=surface(true), sole=surface(false);
    function rim(base,top,color,metalness) {
      const position=[], faces=[];
      for(const side of [-1,1]){
        for(let i=0;i<count;i++){
          const [x,w]=profile[i];
          const n=position.length/3;
          position.push(x,rise(x)+base,side*w,x,rise(x)+top,side*w);
          if(i)faces.push(...(side>0?[n-2,n,n-1,n,n+1,n-1]:[n-2,n-1,n,n,n-1,n+1]));
        }
      }
      const geometry=new T.BufferGeometry();
      geometry.setAttribute('position',new T.Float32BufferAttribute(position,3));
      geometry.setIndex(faces);geometry.computeVertexNormals();
      const mesh=new T.Mesh(geometry,new T.MeshStandardMaterial({color,metalness,roughness:.48,side:T.DoubleSide}));
      mesh.name=metalness?'Carres en acier':'Chant en fibre';
      parent.add(mesh);
      return geometry;
    }
    const bands=[deck,sole,rim(.005,.031,0x281e21,0),rim(0,.006,0xdbe3e5,.72)];
    const original=bands.map(g=>g.attributes.position.array.slice());
    for(const g of bands)g.attributes.position.setUsage(T.DynamicDrawUsage);
    let last = -Infinity;
    return {flex(crouch,impact,air,time){
      if(time-last<.03&&time>=last)return;
      last=time;
      const load=.027*crouch+.035*impact-.009*air;
      bands.forEach((g,b)=>{
        const positions=g.attributes.position;
        for(let i=0;i<positions.count;i++){
          const x=positions.getX(i);
          positions.setY(i,original[b][i*3+1]+load*smooth(.28,.88,Math.abs(x)));
        }
        positions.needsUpdate=true;
        g.computeVertexNormals();
      });
    }};
  }

  // Le repère du personnage suit les carres. +X va au nez de la planche, -Z aux orteils.
  // Les pièces d’un même os partagent un maillage et des couleurs de sommets.
  function riderTailor(T, cloth) {
    const points = [], indices = [], dyes = [];
    let origin = 0, angle = 0;
    const colour = new T.Color();
    const pivot = (x=0, a=0) => {origin=x; angle=a;};
    const power = (x,k) => Math.sign(x)*Math.abs(x)**k;
    function put(x,y,z,c) {
      points.push(origin+x*Math.cos(angle)+z*Math.sin(angle),y,z*Math.cos(angle)-x*Math.sin(angle));
      colour.setHex(c);
      dyes.push(colour.r,colour.g,colour.b);
    }
    function quad(a,b,c,d) { indices.push(a,b,c,a,c,d); }
    // Une coupe horizontale donne la hauteur, les rayons, le déport, la teinte et le biais du pli.
    function cut(base, rows, x=0, z=0, powerK=.82, count=18, pattern) {
      for (let i=0;i<rows.length;i++) {
        const [y,w,h,dz=0,dye=base,tilt=0,dx=0] = rows[i];
        const start = points.length/3;
        for (let j=0;j<count;j++) {
          const u=j*TAU/count, nx=power(Math.cos(u),powerK),nz=power(Math.sin(u),powerK);
          const color=pattern ? pattern(dye,y,nx,nz) : dye;
          put(x+dx+nx*w,y+tilt*(nx+.35*nz),z+dz+nz*h,color);
          const a=start+j,b=start+(j+1)%count;
          if(i) quad(a-count,a,b,b-count);
        }
        for(let j=1;j<count-1;j++){
          if(!i)indices.push(start,start+j,start+j+1);
          if(i===rows.length-1)indices.push(start,start+j+1,start+j);
        }
      }
    }
    function bead(c,x,y,z,w,h,d,az=0,ax=0,ball=false){
      const o=points.length/3, shape=ball?new T.SphereGeometry(1,14,9):new T.BoxGeometry(2,2,2);
      shape.scale(w,h,d).rotateX(ax).rotateZ(az).translate(x,y,z);
      const a=shape.attributes.position;
      for(let j=0;j<a.count;j++)put(a.getX(j),a.getY(j),a.getZ(j),c);
      for(const i of shape.index.array)indices.push(o+i);
      shape.dispose();
    }
    function welting(color, points, radius, stitches=false, thread=0xffd478) {
      const rail = new T.CatmullRomCurve3(points.map(([x,y,z])=>new T.Vector3(x,y,z)));
      const length = rail.getLength();
      const loops = Math.min(42,Math.max(4,Math.ceil(length / .013)));
      const geometry = new T.TubeGeometry(rail, loops, radius, 6);
      const offset=pointsCount();
      const position=geometry.attributes.position;
      for(let j=0;j<position.count;j++)put(position.getX(j),position.getY(j),position.getZ(j),color);
      for(const i of geometry.index.array)indices.push(offset+i);
      geometry.dispose();
      if(stitches){
        const nodes=Math.ceil(length/.018);
        for(let i=1;i<nodes;i++){
          const v=rail.getPointAt(i/nodes);
          const tangent=rail.getTangentAt(i/nodes);
          const angle=Math.atan2(-tangent.x,tangent.y);
          bead(thread,v.x,v.y,v.z+(v.z>0?.003:-.003),.0014,.004,.002,angle,.0,false);
        }
      }
    }
    const pointsCount=()=>points.length/3;
    const pad=(c,x,y,z,w,h,d,az=0,ax=0)=>bead(c,x,y,z,w,h,d,az,ax,true);
    function mesh(parent,name,material=cloth) {
      const geo=new T.BufferGeometry();
      geo.setAttribute('position',new T.Float32BufferAttribute(points,3));
      geo.setAttribute('color',new T.Float32BufferAttribute(dyes,3));
      geo.setIndex(indices);geo.computeVertexNormals();
      const p=new T.Mesh(geo,material); p.name=name; parent.add(p);
      points.length=indices.length=dyes.length=0;
      pivot();
      return p;
    }
    return {cut,bead,pad,mesh,pivot,put,quad,size:()=>points.length/3,welting};
  }

  function createRider(T) {
    const limb=(parent,name)=>{
      const o=new T.Group();o.name=name;parent.add(o);return o;
    };
    const group = new T.Group();
    group.name = 'Julien Bérard';
    const body=limb(group,'Appui'), upper=limb(body,'Buste'), head=limb(upper,'Regard');
    const ink=0x0d1523, black=0x12141b, midnight=0x1c2a3c, jeans=0x30435a, slate=0x526278;
    const sun=0xe5a036, gold=0xe4ac4b, light=0xeeba60, fold=0xa66225, amber=0xc08430;
    const blue=0x174954, lagoon=0x2e7379, ice=0x99ccce, ivory=0xe6ddc9, chili=0xcf362d, red=0x7d1b23;
    const shell = clothMaterial(T);
    const plastic = new T.MeshPhysicalMaterial({vertexColors:true,roughness:.65,clearcoat:.22,clearcoatRoughness:.65});
    const helmet = new T.MeshPhysicalMaterial({vertexColors:true,roughness:.56,clearcoat:.34,clearcoatRoughness:.46});
    const thread = new T.Color(), trim = new T.Color();
    const tinted=(dye,color,amount)=>thread.setHex(dye).lerp(trim.setHex(color),amount).getHex();
    const visor = new T.MeshPhysicalMaterial({
      vertexColors:true, roughness:.23, metalness:.26, clearcoat:1, clearcoatRoughness:.18,
      emissive:0x5c2418, emissiveIntensity:.28
    });
    const {cut,bead,pad,mesh,pivot,put,quad,welting}=riderTailor(T,shell);
    const vector=()=>new T.Vector3();
    // Patin cintré et deux spatules relevées, avec les mêmes motifs sous les deux pieds.
    const ski = makeBoard(T, body);
    for(const side of [-1,1]){
      pivot(.312*side,-.27*side);
      // Semelle, chausson, spoiler arrière, sangles et crémaillères.
      cut(ink,[[.031,.083,.15],[.043,.089,.161,0,ivory],[.058,.09,.16],[.064,.079,.151]],0,0,.49);
      cut(ink,[[.058,.079,.148],[.072,.081,.151,0,slate],[.082,.079,.149],
        [.124,.074,.142,.004,midnight],[.151,.074,.112,.024],[.196,.072,.089,.036,jeans],
        [.244,.075,.082,.021,ink],[.264,.072,.078,.016,midnight]],0,0,.69);
      cut(black,[[.064,.082,.024],[.123,.087,.031,-.01,blue],[.192,.078,.026,-.019],
        [.259,.075,.022,-.031,lagoon],[.275,.064,.013,-.034,blue]],0,.139,.62,12);
      for (const z of [-.093,-.012]) {
        const y=z<-.05?.126:.166;
        pad(black,0,y,z,.097,.038,.033,0,.45);
        pad(z<-.05?lagoon:ice,0,y+.01,z-.004,.098,.032,.024,0,.45);
        for(const ss of [-1,1]) {
          bead(ink,ss*.085,y-.004,z,.012,.022,.03,0,.24);
          bead(ivory,ss*.096,y,z,.005,.009,.021,0,.24);
        }
      }
      pad(chili,0,.21,-.066,.028,.03,.013);
      pad(black,0,.21,-.078,.016,.018,.006);
      pivot();
    }
    mesh(body,'Bottes et fixations',plastic);
    // Blouson : jupe pare-neige, taille, plis obliques, empiècement et col.
    cut(midnight,[[-.139,.093,.083],[-.114,.17,.132,.011,midnight],[-.074,.213,.161,.014,jeans],[.044,.194,.151,0,midnight],[.088,.155,.132]]);
    cut(sun,[[-.064,.202,.16,.006,fold,.009],[-.027,.224,.172,.003,amber,.011],
      [-.008,.224,.172,0,gold,.013],[.003,.217,.165,.005,fold,.013],[.046,.224,.177,0,sun,-.011],
      [.069,.209,.161,-.005,amber,.011],[.099,.203,.159,.006,gold,-.012],[.123,.194,.15,.008,amber,-.016],
      [.169,.199,.158,0,sun,.011],[.265,.211,.171,0,sun,-.018],[.354,.234,.175,-.006,gold,.005],
      [.421,.244,.157,-.003,sun],[.479,.214,.137,0,gold],[.505,.159,.131,.006,light],[.514,.116,.11]],0,0,.81,30,(dye,y,x,z)=>{
      const shoulder=smooth(.358,.488,y-.059*z)*smooth(.46,.86,Math.abs(x));
      return tinted(dye,0xa46028,.49*shoulder);
    });
    for(const s of [-1,1]){
      // Harnais cousu au sac et bretelles rembourrées.
      pad(ink,s*.139,.393,-.129,.039,.127,.032,-s*.2,.2);
      pad(jeans,s*.144,.391,-.145,.027,.093,.027,-s*.18,.2);
      welting(ink,[[s*.127,.427,-.142],[s*.153,.477,-.119],[s*.173,.511,-.055],
        [s*.175,.504,.043],[s*.158,.473,.123],[s*.14,.428,.154]],.026);
      welting(jeans,[[s*.132,.445,-.165],[s*.156,.498,-.123],[s*.178,.531,-.046],
        [s*.174,.519,.071],[s*.156,.469,.155]],.009);
      bead(ink,s*.078,.31,-.18,.084,.013,.008);
      bead(ink,s*.142,.38,-.171,.028,.016,.009,-s*.13);
      bead(lagoon,s*.142,.382,-.181,.021,.006,.003,-s*.13);
      welting(0x865322,[[s*.173,.098,-.105],[s*.147,.134,-.13],[s*.128,.174,-.145],[s*.101,.202,-.154]],.006,true,0xe3aa54);
      bead(ink,s*.151,.13,-.138,.009,.017,.007,-s*.44);
      welting(amber,[[s*.192,.244,-.06],[s*.181,.302,-.101],[s*.176,.363,-.111],
        [s*.19,.429,-.108],[s*.207,.452,-.075]],.0033,true,0xc3893c);
    }
    bead(midnight,0,.308,-.189,.028,.021,.008);
    bead(ice,0,.308,-.198,.011,.009,.003);
    for(const [y,z,h] of [[.063,-.164,.063],[.189,-.161,.067],[.342,-.176,.092],[.458,-.151,.043]])
      bead(ink,0,y,z,.007,h,.006,0,y>.4?.29:0);
    welting(0xc2863c,[[-.209,.361,.088],[-.153,.402,.138],[-.057,.425,.153],[.061,.421,.148],[.157,.405,.136],[.216,.369,.09]],.005,true,0xe7b56b);
    welting(0x996323,[[-.212,.02,.096],[-.129,.017,.149],[-.042,.011,.167],[.083,.022,.157],[.169,.036,.128],[.212,.048,.077]],.005,true,0xe6ad52);
    // Sac dorsal avec poche à pelle, boudin, cordons, boucles et passepoil.
    cut(midnight,[[.061,.113,.067],[.084,.163,.095,0,ink],[.148,.172,.109,0,midnight],
      [.331,.168,.1,.004,jeans],[.44,.152,.087,-.004,midnight],[.471,.132,.066,-.018,ink]],0,.196,.62);
    cut(blue,[[.113,.104,.018],[.139,.137,.036,0,blue],[.171,.138,.043,0,lagoon],
      [.296,.132,.038,0,blue],[.346,.119,.021,-.005,blue],[.354,.097,.012,-.005,midnight]],0,.297,.63);
    cut(midnight,[[.362,.149,.092],[.389,.166,.101,0,ink],[.413,.162,.105,0,slate],
      [.465,.151,.088,-.005,jeans],[.497,.128,.057,-.014,midnight]],0,.205,.66);
    for(const s of [-1,1]){
      pad(blue,s*.166,.209,.204,.031,.107,.081);
      welting(0x608887,[[s*.10,.11,.305],[s*.136,.141,.327],[s*.143,.218,.342],[s*.137,.299,.338],[s*.12,.34,.324],[s*.09,.363,.314]],.003,true,0xa3b7aa);
      welting(ink,[[s*.144,.144,.302],[s*.176,.19,.276],[s*.182,.265,.255],[s*.174,.332,.237]],.006);
      // Sangles de compression, boucle et tirette.
      for (const [y,z] of [[.178,.335],[.325,.331]]) {
        pad(ink,s*.112,y,z,.06,.015,.013,-s*.18,.12);
        bead(black,s*.098,y,z+.016,.026,.016,.005,-s*.18);
        bead(0x94a9a2,s*.10,y+.002,z+.023,.011,.006,.003,-s*.18);
        bead(blue,s*.158,y-.01,z-.022,.003,.009,.022);
      }
    }
    const pin=0xdec4a2;
    bead(0x24414c,0,.261,.345,.057,.044,.002);
    welting(pin,[[-.039,.247,.349],[-.014,.28,.35],[.001,.263,.35],[.018,.283,.349],[.038,.246,.349]],.003);
    welting(pin,[[-.031,.235,.349],[.031,.235,.349]],.002);
    bead(chili,0,.408,.314,.035,.01,.004);
    bead(ivory,.023,.409,.321,.008,.003,.002);
    welting(ink,[[-.047,.481,.184],[-.028,.528,.192],[.02,.531,.197],[.044,.486,.207]],.007);
    // Capuche repliée sous le casque.
    cut(fold,[[.36,.091,.068,.035],[.393,.145,.119,.048,fold],[.475,.181,.147,.025,sun,-.014],
      [.508,.174,.144,.013,gold],[.542,.143,.105,0,light],[.55,.105,.077,0,amber]],0,.053,.82);
    cut(red,[[.467,.094,.1],[.496,.136,.127,-.017,chili,.01],[.53,.129,.125,-.014,red,-.011],
      [.555,.136,.118,-.012,chili,-.011],[.58,.116,.105]],0,0,.91);
    mesh(upper,'Coque safran et sac de raid');
    // Casque en trois galbes, masque miroir orange et passe-montagne.
    cut(ink,[[-.112,.064,.063,-.029],[-.091,.083,.081,-.024],[-.045,.102,.107,0,midnight],
      [.01,.11,.119],[.051,.109,.115],[.093,.082,.092]],0,0,.78);
    pad(0xc87b59,0,-.038,-.089,.088,.054,.047);
    pad(0xd58a63,0,-.043,-.129,.026,.023,.021);
    cut(ink,[[-.099,.06,.053,-.034],[-.083,.078,.081,-.036,midnight],[-.063,.084,.092,-.034],
      [-.051,.09,.091,-.025]],0,0,.7);
    mesh(head,'Balaclava');
    cut(midnight,[[-.029,.123,.123,.011,ink],[-.014,.133,.137,.008,ink],[.038,.141,.15,.001,midnight],
      [.075,.133,.145,.005,jeans],[.106,.108,.122,.009,jeans],[.135,.069,.083,.015,slate],[.148,.024,.029,.016,slate]],0,0,.92,30,(dye,y,x,z)=>{
      const panel=smooth(.06,.085,y)*smooth(.82,.93,Math.abs(x+.03*z));
      return tinted(dye,0x263346,.48*panel);
    });
    cut(black,[[-.008,.142,.154,.002,black],[.001,.143,.157,.002,jeans],[.027,.143,.155,.003,slate],
      [.034,.14,.15,.003,ink]],0,0,.94,24);
    pad(ink,0,.039,-.085,.137,.026,.096,0,.1);
    pad(black,0,-.001,-.097,.132,.066,.083);
    mesh(head,'Coque du casque et écran en mousse',helmet);
    cut(chili,[[-.044,.066,.017,-.013,0x722341],[-.029,.099,.034,0,0xb63827],
      [.011,.12,.042,.006,0xff7022],[.029,.111,.038,.002,0xffbc2b],[.034,.095,.03,0,ivory]],0,-.146,.83,30);
    mesh(head,'Écran miroir cuivre',visor);
    for(const s of [-1,1]){
      pad(ink,s*.106,-.044,.028,.021,.054,.05);
      bead(black,s*.14,.009,-.023,.008,.023,.032);
      bead(lagoon,s*.149,.01,-.023,.003,.012,.02);
      pad(0x0d1523,s*.078,.114,.007,.012,.011,.055,-s*.3);
      pad(ink,s*.115,.078,.032,.014,.012,.038);
      pad(0xffde74,s*.077,.01,-.172,.006,.02,.006,-.51);
    }
    for(const x of [-.033,.033]) bead(ivory,x,.012,.161,.014,.01,.004,-.46);
    for (const [x, y, z] of [[-.057,.126,.055],[-.028,.135,.066],[0,.139,.07],[.028,.135,.066],[.057,.126,.055]])
      pad(black,x,y,z,.007,.004,.024,0,-.13);
    welting(ink,[[-.123,.013,.09],[-.085,.019,.128],[0,.02,.151],[.085,.019,.128],[.123,.013,.09]],.009);
    for(const s of [-1,1]){
      bead(red,s*.068,.018,.137,.021,.005,.006,-s*.07);
      bead(0xf1dfbc,s*.067,.019,.144,.008,.004,.0015,-s*.07);
    }
    mesh(head,'Ventilation et sangle du casque',plastic);
    const legs=[],arms=[];
    for(const s of [-1,1]){
      // Axes des morceaux articulés : Y local suit l’os, de la racine vers l’extrémité.
      cut(jeans,[[-.071,.062,.07,.008,midnight],[-.019,.117,.127,0,midnight],
        [.064,.13,.133,.008,jeans],[.166,.122,.121,0,jeans],[.227,.112,.115,-.004,midnight,.018],
        [.255,.113,.116,-.005,jeans,.018],[.31,.102,.11,0,jeans,-.025],
        [.366,.106,.106,-.006,jeans,.012],[.404,.112,.112,.002,jeans],[.44,.103,.105,.005,jeans],
        [.475,.089,.092,.008,midnight],[.502,.06,.062,.007,midnight],[.523,.018,.02,.004,midnight]],0,0,.84,20,(dye,y,x,z)=>{
          const panel=smooth(.21,.30,y)*smooth(.28,.65,-z);
          return tinted(dye,0x172b3b,.39*panel);
        });
      pad(midnight,s*.107,.19,.012,.024,.095,.077);
      welting(slate,[[s*.119,.114,.046],[s*.137,.163,.028],[s*.133,.231,.019],[s*.122,.27,.005]],.0028,true,0x596378);
      welting(ink,[[s*.097,.14,-.066],[s*.12,.21,-.055],[s*.11,.276,-.037]],.003);
      bead(ink,s*.13,.151,.012,.005,.011,.061);
      bead(lagoon,s*.136,.152,-.024,.003,.005,.017);
      const thigh=mesh(body,'Pantalon cargo');
      cut(jeans,[[-.055,.037,.037],[-.036,.065,.065,0,midnight],[.018,.084,.084,0,jeans],[.074,.099,.102,-.003,midnight,.014],
        [.101,.107,.102,.003,jeans,-.019],[.195,.089,.088,0,jeans],[.248,.088,.098,.002,midnight,.016],
        [.28,.095,.099,0,slate,.013],[.294,.096,.094,0,jeans,-.009],[.304,.087,.087,0,midnight,-.012],
        [.329,.092,.098,.006,jeans,.009],[.363,.096,.096,.001,ink],[.378,.093,.091,0,midnight]],0,0,.83,20,(dye,y,x,z)=>{
          const cuff=smooth(.28,.36,y)*smooth(.5,.95,z);
          return tinted(dye,0x243b51,.4*cuff);
        });
      welting(0x586579,[[s*.081,.032,.048],[s*.087,.115,.046],[s*.071,.215,.056],[s*.077,.301,.043],[s*.079,.35,.043]],.003,true,0x586579);
      const calf=mesh(body,'Guêtre');
      legs.push({thigh,calf});
      cut(sun,[[-.087,.026,.033,0,light],[-.059,.077,.081,0,gold],[-.009,.103,.106,0,gold],
        [.048,.105,.103],[.117,.096,.095,-.005,sun,.014],[.157,.092,.083,.007,amber,-.017],
        [.177,.095,.092,.004,gold,-.018],[.234,.084,.085,0,sun,.013],[.266,.091,.086,-.005,gold,.021],
        [.307,.091,.092,.001,sun],[.353,.082,.08,0,amber],[.386,.054,.054,0,amber],[.402,.018,.018,0,amber]],0,0,.87,22,(dye,y,x,z)=>{
          const panel=smooth(.023,.16,y)*smooth(.34,.81,s*x+z*.15);
          return tinted(dye,0xd18d32,.52*panel);
        });
      welting(0xab752a,[[s*.088,.007,.065],[s*.095,.079,.053],[s*.084,.159,.059],
        [s*.073,.238,.052],[s*.076,.305,.047]],.003,true,0xd1a045);
      if(s===-1){
        pad(midnight,-.095,.099,.014,.017,.041,.046);
        bead(ice,-.111,.102,.022,.004,.008,.013);
      }
      const sleeve=mesh(body,'Manche raglan');
      cut(sun,[[-.056,.047,.044,0,amber],[.008,.067,.067],[.055,.09,.083,0,gold,.016],
        [.075,.081,.079,.002,amber,.018],[.12,.08,.08,0,sun,-.011],[.178,.075,.071,-.001,gold,.014],
        [.21,.064,.067,0,amber,-.015],[.235,.071,.071,0,gold,-.01],[.254,.07,.069,0,sun],
        [.26,.065,.062,0,midnight],[.286,.065,.062,0,ink],[.297,.055,.054,0,jeans]],0,0,.88);
      welting(0xae7228,[[s*.064,.051,.056],[s*.063,.116,.048],[s*.061,.183,.042],[s*.057,.249,.037]],.003,true,0xcb9b46);
      bead(ink,s*.06,.23,.012,.018,.017,.036,-s*.13);
      bead(0x9b783a,s*.075,.23,.012,.004,.008,.018,-s*.13);
      const forearm=mesh(body,'Manchette');
      cut(ink,[[-.043,.051,.041,0,black],[-.006,.06,.049,0,midnight],[.036,.057,.046,0,jeans],
        [.081,.051,.039,-.005,midnight],[.115,.044,.032,-.019,ink],[.132,.028,.018,-.028,black]],0,0,.67,12);
      pad(midnight,-s*.049,.043,-.021,.028,.052,.025,s*.31,-.34);
      for(const u of [-.034,-.012,.011,.033])pad(ink,u,.104,-.022,.014,.032,.029,0,-.28);
      pad(jeans,0,.045,.031,.047,.031,.016);
      bead(blue,0,-.008,.047,.029,.012,.004);
      const glove=mesh(body,'Gant');
      arms.push({sleeve,forearm,glove});
    }
    const scarf=limb(body,'Écharpe');
    for(let i=0;i<=12;i++){
      put(0,0,0,i===9?ivory:red); put(0,0,0,i===9?ivory:chili); put(0,0,0,i===9?ivory:chili);
      if(i)for(let k=0;k<2;k++){const a=i*3+k;quad(a-3,a-2,a+1,a);}
    }
    const fabric=clothMaterial(T);fabric.side=T.DoubleSide;
    const tail=mesh(scarf,'Pan flottant',fabric);
    tail.geometry.attributes.position.setUsage(T.DynamicDrawUsage);tail.frustumCulled=false;
    group.traverse(part => {
      if (!part.isMesh) return;
      part.castShadow = true;
      part.receiveShadow = true;
    });
    return {group, body, flexBoard:ski.flex, upper, head, legs, arms, tail, scarf,
      vec:Array.from({length:14},vector), basis:new T.Matrix4(), forward:new T.Vector3(1,0,0)};
  }

  function updateRider(r, p) {
    const {body, upper, head, tail, scarf, legs, arms, basis}=r;
    const time=p.time??0, dt=clamp(p.dt??1/60,0,.1), lean=clamp(p.lean??0,-1,1);
    const speed=p.speed??0, turn=Math.abs(lean);
    const flight=clamp(p.air??0,0,1), airborne=flight>.05;
    const clean=1-smooth(.79,.99,p.phase??0);
    const grab=smooth(.03,.94,p.grab??0)*clean*flight;
    const method=smooth(.03,.96,p.method??0)*grab;
    const inertia=flight*(1-smooth(.06,.42,p.phase??0));
    const wave=Math.sin(time*3.1), sway=Math.sin(time*1.65);
    const landing=r.load=mix(r.load??0,clamp(p.landing??0,0,1),react(19,dt));
    const wanted=clamp((p.crouch??p.tuck??0)+.33*(p.boost??0)+.19*landing,0,1);
    const power=r.power=mix(r.power??wanted,wanted,react(18,dt));
    const lead=1, spotted=1, bow=lean;
    const banking=.36*bow*(1-flight)+flight*(.1+.44*grab+.57*method);
    const noseDip=-(.12*flight+.14*grab+.33*method)*lead;
    body.rotation.set(banking,Math.PI*.5-.24-.115*lean-.22*method,noseDip,'YXZ');
    // La levée accompagne la carre et laisse le patin au contact de la neige.
    body.position.y=.019+.147*Math.abs(Math.sin(banking))*(1-flight);
    r.flexBoard(power,landing,flight,time);
    const facing=airborne?1-.3*method:lead;
    const settle=react(14,dt);
    r.face=r.face===undefined?facing:mix(r.face,facing,settle);
    const gaze=r.face;
    const tuck=clamp(power*(1-flight)+.43*flight+.08*turn+.53*grab,0,1);
    const breathe=.012*wave+.004*Math.sin(10.2*time);
    const height=mix(.904-.273*tuck-.058*turn-.048*landing-.092*grab+breathe,.494,method);
    const weight=.048*spotted+.023*lean-.102*grab*lead+.11*method;
    upper.position.set(weight,height,mix(.082+.073*tuck+.04*bow-.019*grab,-.19,method));
    upper.rotation.set(mix(-.253-.47*tuck-.54*grab-.13*bow,.35,method),
      mix(-.53*gaze+.125*inertia+.095*lean-.035*sway,-.51*lead,grab)-.17*method*lead,
      mix(mix(-.072*spotted+.06*wave-.2*power*spotted,.29*lead,grab),-.84,method),'YZX');
    head.position.set(0,.607,-.048);
    head.rotation.set(.138+.39*tuck+.43*grab-.66*method,-.952*gaze-.14*lean+.09*inertia+.049*sway,
      .075*spotted-.097*lean-.086*grab*lead,'YXZ');
    const [foot,knee,hip,hand,elbow,shoulder,pole,dir,normal,axis,sideAxis,tangent,reach,anchor]=r.vec;
    // Deux segments de longueur constante et un pôle de flexion, y compris au pied inversé.
    function joint(a,b,bend,mid,l1,l2) {
      dir.subVectors(b,a);
      const n=Math.max(.001,dir.length());
      dir.multiplyScalar(1/n);
      const projection=clamp(.5*(n+(l1*l1-l2*l2)/n),0,l1);
      normal.copy(bend).addScaledVector(dir,-bend.dot(dir)).normalize();
      mid.copy(a).addScaledVector(dir,projection).addScaledVector(normal,Math.sqrt(Math.max(0,l1*l1-projection*projection)));
    }
    function aim(part,a,b,len) {
      axis.subVectors(b,a); const distance=axis.length(); axis.normalize();
      sideAxis.copy(r.forward).addScaledVector(axis,-axis.x);
      if(sideAxis.lengthSq()<.002)sideAxis.set(0,0,1);
      tangent.crossVectors(sideAxis,axis).normalize();sideAxis.crossVectors(axis,tangent).normalize();
      part.position.copy(a);part.scale.y=distance/len;
      part.quaternion.setFromRotationMatrix(basis.makeBasis(sideAxis,axis,tangent));
    }
    for(let i=0;i<2;i++){
      const side=i*2-1;
      const leg=legs[i],arm=arms[i];
      hip.set(weight+.109*side,height-.012,upper.position.z+.019);
      foot.set(.312*side,.167,.029);
      pole.set(side*(.29+.17*grab+.26*method)-.043*bow,.16*method,-1);
      joint(hip,foot,pole,knee,.43,.423);
      aim(leg.thigh,hip,knee,.431);
      aim(leg.calf,knee,foot,.425);
      shoulder.set(side*.206,.408,-.003).applyQuaternion(upper.quaternion).add(upper.position);
      const front=side*spotted;
      const catching=grab*(side===-lead ? 1-method : method);
      const high=grab-catching;
      const drift=Math.sin(time*2.35+side*1.42);
      const horizon=clamp(.55*turn+.82*flight-.47*tuck-.34*inertia,0,1);
      reach.set(side*(.34+.188*horizon+.067*front-.083*tuck)+.045*spotted,
        -.41+.26*horizon+.08*front+.045*drift+.085*lean*side-.12*tuck+.28*high,
        -.167+.184*front-.109*bow+.089*drift+.25*high-.11*inertia+.18*power);
      reach.setLength(.597+.042*horizon-.05*tuck);
      hand.copy(shoulder).add(reach);
      hand.x+=.155*high*lead;
      hand.y+=.36*high*method;
      if(side===-lead) hand.lerp(anchor.set(-.47,.37,-.24).add(shoulder),.82*method);
      if(catching>0) hand.lerp(anchor.set(lead*mix(-.052,.189,method),.117,mix(-.222,.196,method)),catching);
      // Le geste contourne le genou sans détendre le coude au-delà du bras.
      hand.z-=.18*Math.sin(catching*Math.PI);
      reach.subVectors(hand,shoulder).clampLength(0,.625);
      hand.copy(shoulder).add(reach);
      // Le bras arrière passe devant le genou pour un indy, puis se libère avant l’impact.
      pole.set(side*(.44+.25*horizon),-.61,.78-.28*bow);
      if(catching>0)pole.lerp(anchor.set(mix(-.24,.49,method)*lead,.15,mix(-1,-.32,method)),catching);
      joint(shoulder,hand,pole,elbow,.329,.302);
      // Préserver le jeu entre les manchettes et les genoux dans les flexions profondes.
      reach.subVectors(hand,elbow);
      const near=clamp(normal.subVectors(knee,elbow).dot(reach)/Math.max(.0001,reach.lengthSq()),0,1);
      normal.copy(elbow).addScaledVector(reach,near).sub(knee);
      const gap=normal.length();
      if(gap<.183) {
        normal.multiplyScalar((.183-gap)/Math.max(gap,.001));
        elbow.addScaledVector(normal,1-.75*catching);
        hand.addScaledVector(normal,1-catching);
      }
      aim(arm.sleeve,shoulder,elbow,.32);
      aim(arm.forearm,elbow,hand,.295);
      arm.glove.position.copy(hand);
      axis.subVectors(hand,elbow).normalize();
      if(catching>0)axis.lerp(anchor.set(0,-.8,mix(.6,-.6,method)),catching).normalize();
      arm.glove.quaternion.setFromUnitVectors(normal.set(0,1,0),axis);
    }
    // Ruban souple attaché au col, avec une onde qui se propage vers l’arrière.
    scarf.position.set(-.114,.538,.016).applyQuaternion(upper.quaternion).add(upper.position);
    const vertices=tail.geometry.attributes.position;
    const flutter=smooth(2,30,speed);
    for(let i=0;i<=12;i++){
      const u=i/12, freq=time*(5+.16*speed)-u*4.3;
      const length=u*(.32+.28*flutter);
      const flap=u*(.036+.045*flutter)*Math.sin(freq);
      const twist=.2+.8*Math.sin(freq*.66);
      for(let j=-1;j<=1;j++){
        const w=j*.031*(1+.18*u);
        vertices.setXYZ(i*3+j+1,-length+.1*method*u,
          -.23*(1-flutter)*u+flap+w*Math.cos(twist),.11*lean*u+.15*flutter*u+w*Math.sin(twist));
      }
    }
    vertices.needsUpdate=true;
    tail.geometry.computeVertexNormals();
  }

  window.createJulien = function createJulien(T) {
    const rider = createRider(T);
    updateRider(rider, {time:0});
    return {
      group: rider.group,
      update(p) { updateRider(rider, p); }
    };
  };
})(window);
