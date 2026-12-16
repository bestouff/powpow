/* Saint-Hilaire-du-Touvet. Géométries dans le repère Lambert-93 du terrain. */
(function(G){
  'use strict';
  G.createStation = function(T, scene, geo, images) {
    const data=geo.station || {};
    const district=new T.Group();
    district.name='Saint-Hilaire-du-Touvet';
    scene.add(district);
    const atlas=new T.Texture(images.savoie);
    atlas.colorSpace=T.SRGBColorSpace;
    atlas.anisotropy=8;
    atlas.needsUpdate=true;
    const lamps={value:0};
    const surface=new T.MeshStandardMaterial({vertexColors:true,map:atlas,roughness:.87,side:T.DoubleSide});
    surface.customProgramCacheKey=()=> 'collet-atlas';
    surface.onBeforeCompile=shader=>{
      shader.uniforms.stationLight=lamps;
      shader.vertexShader='attribute float tile; varying float cell;\n'+shader.vertexShader.replace('#include <uv_vertex>','#include <uv_vertex>\ncell=tile;');
      shader.fragmentShader='varying float cell; uniform float stationLight;\n'+shader.fragmentShader
        .replace('#include <map_fragment>',`
          if(cell>=0.0){
            bool roof=cell>=16.;
            float atlasIndex=roof?cell-6.:cell;
            vec2 tileOrigin=vec2(mod(atlasIndex,4.),3.-floor(atlasIndex/4.));
            vec2 uv=(tileOrigin+.008+.984*fract(vMapUv))*.25;
            #if __VERSION__ >= 300
            vec4 tileColor=textureGrad(map,uv,dFdx(vMapUv)*.246,dFdy(vMapUv)*.246);
            #else
            vec4 tileColor=texture2D(map,uv);
            #endif
            if(roof){
              vec2 s=vMapUv;
              float shift=sin(s.x*.73+.65*cos(s.y*.98))+sin(s.y*.7-.29*s.x)+.25*cos(s.x*2.8+s.y*1.94);
              float snowpack=smoothstep(-1.67,-.56,shift);
              vec3 shingle=tileColor.rgb*vec3(.67,.68,.73)+vec3(.118,.124,.144);
              diffuseColor.rgb*=mix(shingle,.96+tileColor.rgb*.14,snowpack);
            }else{
              float contrast=cell>=7.5&&cell<9.5?.26:.79;
              diffuseColor.rgb*=mix(vec3(.69),tileColor.rgb*1.08,contrast);
            }
          }`)
        .replace('#include <emissivemap_fragment>',`
          #include <emissivemap_fragment>
          if(cell< -1.5)totalEmissiveRadiance+=stationLight*diffuseColor.rgb;`);
    };
    const ground=new T.MeshStandardMaterial({vertexColors:true,map:atlas,roughness:1,side:T.DoubleSide,polygonOffset:true,polygonOffsetFactor:-1,polygonOffsetUnits:-2});
    ground.customProgramCacheKey=surface.customProgramCacheKey;
    ground.onBeforeCompile=surface.onBeforeCompile;

    const cube=new T.BoxGeometry(1,1,1).toNonIndexed();
    const tube=new T.CylinderGeometry(.5,.5,1,8).toNonIndexed();
    const rot=new T.Quaternion(), temp=new T.Vector3(), center=new T.Vector3(), alpha=new T.Vector3();
    const up=new T.Vector3(0,1,0), transform=new T.Matrix4(), euler=new T.Euler();
    const snow=0xf4f8fc, ember=0xf8a65b;
    const c=new T.Color();
    const m=(a,b,t)=>a+(b-a)*t;
    const clip=(v,l,h)=>Math.max(l,Math.min(h,v));
    const gap=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
    const XYZ=(x,y,h)=>[x-geo.x0,h,geo.y0-y];
    const to3=(x,y,h=0)=>XYZ(x,y,geo.height(x,y)+h);
    function group(name) {
      const room=new T.Group();
      room.name=name;
      district.add(room);
      return room;
    }
    function batch() {
      const pos=[],uv=[],cells=[],rgb=[];
      function shape(coords,color,cell=-1,map=[[0,0],[1,0],[1,1],[0,1]]){
        c.set(color);
        for(const t of coords.length===3?[0,1,2]:[0,1,2,0,2,3]){
          pos.push(...coords[t]);
          uv.push(...map[t]);
          rgb.push(c.r,c.g,c.b);
          cells.push(cell);
        }
      }
      function primitive(g,x,y,z,w,h,d,color,cell=-1,yaw=0,axis=null,period=2) {
        center.set(x,y,z);
        if(axis)rot.setFromUnitVectors(up,axis);
        else rot.setFromEuler(euler.set(0,yaw,0));
        transform.compose(center,rot,alpha.set(w,h,d));
        c.set(color);
        const p=g.attributes.position,q=g.attributes.uv;
        for(let i=0;i<p.count;i++){
          temp.fromBufferAttribute(p,i).applyMatrix4(transform);
          pos.push(temp.x,temp.y,temp.z);
          uv.push((q?.getX(i)??0)*Math.max(w,d)/period,(q?.getY(i)??0)*h/period);
          rgb.push(c.r,c.g,c.b);
          cells.push(cell);
        }
      }
      function block(x,y,z,w,h,d,color,cell=-1,yaw=0) {
        primitive(cube,x,y,z,w,h,d,color,cell,yaw);
      }
      function strut(a,b,diameter,color,circular=false,cell=-1,thickness=diameter){
        temp.set(b[0]-a[0],b[1]-a[1],b[2]-a[2]);
        const length=temp.length();
        if(length<.00001)return;
        const axis=temp.clone().multiplyScalar(1/length);
        primitive(circular?tube:cube,(a[0]+b[0])*.5,(a[1]+b[1])*.5,(a[2]+b[2])*.5,
                  diameter,length,thickness,color,cell,0,axis);
      }
      function geometry(){
        const geom=new T.BufferGeometry();
        geom.setAttribute('position',new T.Float32BufferAttribute(pos,3));
        geom.setAttribute('uv',new T.Float32BufferAttribute(uv,2));
        geom.setAttribute('color',new T.Float32BufferAttribute(rgb,3));
        geom.setAttribute('tile',new T.Float32BufferAttribute(cells,1));
        geom.computeVertexNormals();
        geom.computeBoundingSphere();
        return geom;
      }
      function build(parent,material,name,shadow=false) {
        if(!pos.length)return;
        const mesh=new T.Mesh(geometry(),material);
        mesh.name=name;mesh.castShadow=shadow;mesh.receiveShadow=shadow||material===ground;
        parent.add(mesh);
        return mesh;
      }
      return {shape,primitive,block,strut,geometry,build};
    }
    function triangles(foot,holes=[]){
      return T.ShapeUtils.triangulateShape(foot.map(p=>new T.Vector2(...p)),holes.map(r=>r.map(p=>new T.Vector2(...p))));
    }
    let seed=942822;
    const random=()=>((seed=Math.imul(seed,1664525)+1013904223|0)>>>0)/4294967296;
    const pick=arr=>arr[Math.floor(random()*arr.length)];

    // Les grands volumes gardent les corniches longues, les épines de béton et les
    // galeries sombres visibles depuis les pistes de Malatrait.

    const sectors=new Map();
    function cluster(x,y){
      const key=[Math.floor(x/230),Math.floor(y/230)].join('/');
      if(!sectors.has(key))sectors.set(key,{solid:batch(),trim:batch(),x,y,signs:[]});
      return sectors.get(key);
    }
    function nameplate(name,bg=0x17363d,fg='#fff8e4'){
      const cvs=document.createElement('canvas');
      const ctx=cvs.getContext('2d');cvs.width=768;cvs.height=160;
      ctx.fillStyle='#'+new T.Color(bg).getHexString();
      ctx.fillRect(0,0,768,160);ctx.strokeStyle='#c8d1c5';ctx.lineWidth=7;
      ctx.strokeRect(13,13,742,134);
      ctx.font='bold 59px "Barlow Condensed", sans-serif';
      ctx.textAlign='center';ctx.textBaseline='middle';ctx.fillStyle=fg;
      ctx.fillText(name.toLocaleUpperCase('fr-FR'),384,82,712);
      const tex=new T.CanvasTexture(cvs);tex.colorSpace=T.SRGBColorSpace;tex.anisotropy=4;
      return new T.MeshBasicMaterial({map:tex,color:0xffffff});
    }
    function sign(parent,p,w,h,text,a=0,bg) {
      const s=new T.Mesh(new T.PlaneGeometry(w,h),nameplate(text,bg));
      s.position.set(...p);s.rotation.y=a;
      parent.add(s);
      return s;
    }
    function walls(b){
      const f=b.footprint, rings=[f,...b.holes], all=rings.flat();
      const cx=f.reduce((a,p)=>a+p[0],0)/f.length,cy=f.reduce((a,p)=>a+p[1],0)/f.length;
      const {trim,solid,signs}=cluster(cx,cy);
      const lodge=b.kind==='restaurant', church=b.kind==='church', train=b.kind==='station';
      const small=b.kind==='abri'||b.kind==='lift_hut', residence=b.kind==='residence';
      const detail=church||train||lodge||[...Object.values(data.places||{})].some(p=>gap(p,[cx,cy])<192);
      const plaster=church||train||lodge||residence||(!small&&random()>.49);
      const tall=b.storeys>2;
      const siding=pick([0x90613e,0x855b43,0xae8056,0x61452f,0x95745e]);
      const stucco=pick([0xf0e3ce,0xeddfc1,0xe6d9c4,0xe8dfce,0xd5cfb8]);
      const trimColor=plaster?0x635246:0x5e493a;
      const eave=Math.max(b.eave,geo.height(cx,cy)+(small?1.8:2.9));
      const rise=clip(b.roof-b.eave, .32, church?5.4:5.5);
      const steepGable=!small&&rise<1.6&&!residence&&!train;
      const base=Math.min(b.base,geo.height(cx,cy));
      const long=f.reduce((long,a,i)=>gap(a,f[(i+1)%f.length])>long.l?{
        a,b:f[(i+1)%f.length],l:gap(a,f[(i+1)%f.length])
      }:long,{l:0});
      if(!long.a)return;
      const nx=(long.b[1]-long.a[1])/long.l,ny=(long.a[0]-long.b[0])/long.l;
      const side=p=>(p[0]-cx)*nx+(p[1]-cy)*ny;
      const sides=f.map(side),low=Math.min(...sides),high=Math.max(...sides),ridge=(low+high)*.5;
      const plinth=h=>Math.min(eave-.85,h+(residence?1.45:1.04));
      const flat=residence&&rise<.67;
      const profile=p=>eave+(flat?.13:Math.max(rise,steepGable?1.98:0)*Math.max(0,1-Math.abs(side(p)-ridge)/Math.max(1,(high-low)*.5)));
      const divide=(a,p,k)=>[m(a[0],p[0],k),m(a[1],p[1],k)];
      function sliceFace(face){
        if(flat)return [face];
        const a=[],d=[];
        for(let i=0;i<face.length;i++){
          const p=face[i],q=face[(i+1)%face.length],v=side(p)-ridge,w=side(q)-ridge;
          if(v>=0)a.push(p);
          if(v<=0)d.push(p);
          if(v*w<0){
            const r=divide(p,q,v/(v-w));a.push(r);d.push(r);
          }
        }
        return [a,d].filter(k=>k.length>=3);
      }
      const panels=triangles(f,b.holes).flatMap(each=>sliceFace(each.map(i=>all[i])));
      const roof_uv=p=>[(p[0]-cx)*.38,(p[1]-cy)*.52];
      const roofColor=train?0xf9eedf:0xf4f8fc;
      for(const row of panels){
        solid.shape(row.map(p=>XYZ(p[0],p[1],profile(p)+.08)),roofColor,train?17:16,row.map(roof_uv));
      }
      const trimSign=[];
      for(let j=0;j<rings.length;j++){
        const ring=rings[j];
        for(let i=0;i<ring.length;i++){
          const src=ring[i],end=ring[(i+1)%ring.length],span=gap(src,end);
          if(span<.06)continue;
          const a0=side(src)-ridge,a1=side(end)-ridge;
          const split=!flat&&a0*a1<0?[src,divide(src,end,a0/(a0-a1)),end]:[src,end];
          const ux=(end[0]-src[0])/span,uy=(end[1]-src[1])/span;
          const yaw=Math.atan2(uy,ux);
          const outward=[uy,-ux];
          const coords=(along,lift,normal=0)=>XYZ(src[0]+ux*along+outward[0]*normal,src[1]+uy*along+outward[1]*normal,lift);
          const face=(low0,low1,top0,top1,tint,tile,a=src,z=end)=>{
            const length=gap(a,z);
            solid.shape([XYZ(a[0],a[1],low0),XYZ(z[0],z[1],low1),XYZ(z[0],z[1],top1),XYZ(a[0],a[1],top0)],tint,tile,
                [[0,0],[length/2.5,0],[length/2.5,(top1-low1)/2.5],[0,(top0-low0)/2.5]]);
          };
          const g0=geo.height(...src),g1=geo.height(...end),floor=Math.min(eave-.97,Math.max(plinth(g0),plinth(g1),base+1.12));
          face(g0-.54,g1-.54,floor,floor,residence?0xb7af9e:0xa99f8d,residence?9:4);
          face(floor,floor,eave,eave,plaster?stucco:siding,plaster?8:pick([0,2,3]));
          for(let k=1;k<split.length;k++){
            const a=split[k-1],z=split[k];
            const top=[XYZ(a[0],a[1],profile(a)),XYZ(z[0],z[1],profile(z))];
            if(!flat)face(eave-.06,eave-.06,top[0][1]+.06,top[1][1]+.06,plaster?stucco:siding,plaster?8:0,a,z);
            solid.strut(top[0],top[1],.18,trimColor,false,-1,.27);
          }
          if(!detail||span<3.12||small)continue;
          if(church){
            const entry=i===0||i===16;
            const doorWidth=entry?1.68:.68,doorHeight=entry?2.47:1.49;
            const y=entry?Math.min(g0,g1)+.21:Math.min(eave-1.68,Math.max(g0,g1)+2.12);
            const c=span*.5,b=y+doorHeight;
            trim.shape([coords(c-doorWidth*.5,y,.13),coords(c+doorWidth*.5,y,.13),coords(c+doorWidth*.5,b,.13),coords(c-doorWidth*.5,b,.13)],
              0x645f56,entry?3:6);
            const arch=(u)=>[c+Math.cos(u)*doorWidth*.5,b+Math.sin(u)*doorWidth*.51];
            for(let k=0;k<8;k++){
              const [a,y]=arch(Math.PI*k/8),[d,h]=arch(Math.PI*(k+1)/8);
              trim.shape([coords(c,b,.134),coords(a,y,.134),coords(d,h,.134)],entry?0x4e3d2c:0x57727b);
              trim.strut(coords(a,y,.17),coords(d,h,.17),.16,0xaeaaa0);
            }
            if(entry){
              const ring=(u)=>coords(c+.562*Math.cos(u),b+1.49+.562*Math.sin(u),.14);
              for(let k=0;k<12;k++)trim.shape([coords(c,b+1.49,.14),ring(k*Math.PI/6),ring((k+1)*Math.PI/6)],0x3f5156);
            }
            continue;
          }
          const w=lodge?1.38:tall?1.28:plaster?1.03:1.13,h=residence?1.56:1.24;
          const bays=Math.floor(span/(residence?2.57:2.7));
          const usable=span-.88;
          const levels=Math.min(b.storeys,Math.max(1,Math.floor((eave-floor+.44)/2.25)));
          const vertical=(eave-floor)/levels;
          for(let n=0;n<levels;n++){
            const row=floor+(n+.43)*vertical;
            const y = Math.max(row,Math.max(g0,g1)+.72);
            if(y+h*.58>eave-.19)continue;
            const deck=span>7&&(residence||(n>0&&!train&&!lodge&&!plaster));
            if(deck){
              const d=residence?1.23:.82,bottom=y-h*.64;
              trim.block(...coords(span*.5,bottom,d*.52),span-.75,.20,d,residence?0xa9a294:trimColor,residence?8:2,yaw);
              trim.block(...coords(span*.5,bottom+.29,d-.015),span-.82,.56,.11,trimColor,0,yaw);
              trim.block(...coords(span*.5,bottom+.62,d-.016),span-.75,.084,.17,0x8c7661,2,yaw);
              for(let k=1;k<bays;k++){
                const along=.44+usable*k/bays;
                trim.block(...coords(along,bottom+.38,d),.081,.63,.115,0xc0ad8e,-1,yaw);
              }
            }
            for(let k=0;k<bays;k++){
              const u=.44+usable*(k+.5)/bays,on=random()>.36;
              trim.block(...coords(u,y,.027),w+.18,h+.16,.095,trimColor,residence?-1:2,yaw);
              trim.block(...coords(u,y,.085),w,h,.044,on?pick([0xe5a46f,0xc28b60,0xe8c389,0xaaa19b]):0x455b67,on?-2:-1,yaw);
              trim.block(...coords(u,y,.116),.059,h,.052,residence?0x9b8772:0xb1845d,-1,yaw);
              trim.block(...coords(u,y-.31,.115),w,.067,.048,trimColor,-1,yaw);
              trim.block(...coords(u,y-h*.51,.154),w+.25,.098,.243,0xc3b4a1,-1,yaw);
              if(!lodge&&!train&&!residence){
                for(const s of [-1,1])
                  trim.block(...coords(u+s*(w*.5+.14),y,.101),.226,h+.11,.108,i%2?0x933f38:0x435f55,3,yaw);
              }
            }
          }
          if(b.name&&!lodge&&span>8&&j===0)trimSign.push({p:coords(span*.5,eave-.47,.29),w:Math.min(11,span*.68),h:.93,yaw:yaw+Math.PI,text:b.name});
        }
      }
      if(lodge){
        // Façade crème, store vert et terrasse au débouché du front de neige.
        const wall=f[0],far=f[1],l=gap(wall,far),u=(far[0]-wall[0])/l,v=(far[1]-wall[1])/l;
        const direction=Math.atan2(v,u),center=[m(wall[0],far[0],.48),m(wall[1],far[1],.48)];
        const at=(a,d,h=.04)=>to3(center[0]+u*a+v*d,center[1]+v*a-u*d,h);
        trim.shape([at(-4.52,.17,3.83),at(4.52,.17,3.83),at(4.52,1.56,3.23),at(-4.52,1.56,3.23)],0x295759);
        trim.block(...at(0,1.51,3.18),9.06,.39,.074,0x285e5a,-1,direction);
        signs.push({p:at(0,1.58,3.21),w:8.03,h:.65,yaw:direction+Math.PI,text:b.name,bg:0x205651});
        for(let i=0;i<5;i++){
          const a=-3.6+i*1.79, d=i%2?3.11:4.47;
          trim.block(...at(a,d,.71),1.25,.11,.73,0x947454,3,direction);
          for(const j of [-1,1]){
            trim.block(...at(a+j*.32,d,.31),.092,.73,.676,0x544d42,-1,direction);
            trim.block(...at(a,d+j*.76,.43),1.21,.087,.23,0xa48a6f,3,direction);
          }
        }
        for(let i=0;i<26;i++){
          const x=-2.9+i%9*.30,y=.34+Math.floor(i/9)*.22;
          trim.primitive(tube,...at(x,.37,y),.25,.44,.27,0xac8c6b,3,direction,
                         new T.Vector3(v,0,u));
        }
      }
      if(church){
        // Le clocher quadrangulaire visible depuis le Pal de Fer.
        const z=geo.height(926198.34,6471785.45),x=198.34+(926000-geo.x0),d=geo.y0-6471785.45;
        const rz=-.665,w=5.64,level=z+13.82,cl=1.03;
        const point=(u,y,v)=>[x+Math.cos(rz)*u+Math.sin(rz)*v,y,d-Math.sin(rz)*u+Math.cos(rz)*v];
        solid.block(x,(z+level)*.5,d,w,level-z+.1,w,0xb7af9a,4,rz);
        solid.block(x,level+.141,d,w+cl*.51,.32,w+cl*.51,0xb7b4a3,6,rz);
        solid.block(x,level-.74,d,w+.18,.22,w+.18,0xc0baac,6,rz);
        for(let k=0;k<4;k++){
          const q=k*Math.PI*.5,corners=[[-w*.57,level+.30,w*.57],[w*.57,level+.30,w*.57],
                       [w*.229,level+4.41,w*.229],[-w*.229,level+4.41,w*.229]];
          const spin=([x,y,z])=>point(x*Math.cos(q)+z*Math.sin(q),y,-x*Math.sin(q)+z*Math.cos(q));
          solid.shape(corners.map(spin),0x445663,10);
          solid.shape([corners[3],corners[2],[0,level+9.76,0]].map(spin),0x536572,10);
          trim.block(...spin([0,level-2.17,w*.503]),1.52,1.93,.11,0x444d4d,2,rz+q);
          for(let j=0;j<5;j++)trim.block(...spin([0,level-2.85+j*.31,w*.516]),1.39,.126,.112,0xa19b89,-1,rz+q);
          trim.block(...spin([0,level-3.78,w*.503]),1.73,.16,.22,0xbbbaab,6,rz+q);
        }
        trim.strut(point(0,level+9.74,0),point(0,level+11.03,0),.084,0x434b45,true);
        trim.strut(point(-.56,level+10.66,0),point(.56,level+10.66,0),.067,0x434b45,true);
      }
      if(b.name&&trimSign.length) {
        trimSign.sort((a,b)=>b.w-a.w).slice(0,3).forEach(s=>signs.push(s));
      }
      // Le volume technique et les conduits sont visibles sur les photographies aériennes.
      if(detail&&!small&&!church&&(tall||random()>.39))for(let i=0;i<(tall?3:1);i++){
        const p=divide([cx,cy],long.a,(i+1)*.19);
        trim.block(...XYZ(p[0],p[1],profile(p)+.56),.59,1.45,.59,0x807068,4);
        trim.block(...XYZ(p[0],p[1],profile(p)+1.27),.77,.13,.77,0x444c4c,10);
      }
    }
    for(const entry of data.buildings||[])if(entry.kind!=='equipment')walls(entry);
    const neighborhoods=[];
    for(const [key,b] of sectors){
      const node=group('Bâtiments et façades • '+key);
      b.solid.build(node,surface,'Emprises du bâti IGN BD TOPO',true);
      const trim=b.trim.build(node,surface,'Fenêtres, garde-corps et balcons');
      for(const s of b.signs)sign(node,s.p,s.w,s.h,s.text,s.yaw,s.bg);
      neighborhoods.push({node,trim,x:b.x-geo.x0,z:geo.y0-b.y});
    }
    const roads=batch(), lots=batch(), props=batch(), lampLights=batch();
    function ribbon(points,width,ink,cell){
      let last=null,length=0;
      const roadOnSnow=(x,y)=>geo.field?.(x-geo.x0,geo.y0-y)||0;
      for(let i=0;i<points.length;i++){
        const [x,y]=points[i],a=points[Math.max(0,i-1)],b=points[Math.min(i+1,points.length-1)];
        const lengthAB=gap(a,b);
        if(lengthAB<.001)continue;
        const u=(b[1]-a[1])/lengthAB,v=(a[0]-b[0])/lengthAB;
        const half=width*.5,edge=.29*Math.sin(x*.99+y*.33);
        const widths=[-half-1.42+edge,-half-.54+.35*edge,-half*.86,half*.86,half+.54-.35*edge,half+1.42-edge];
        const pts=widths.map((w,j)=>{
          const a=x+w*u,b=y+w*v,cover=roadOnSnow(a,b);
          const height=[-.15,.19,.17,.17,.19,-.15][j]-.94*Math.max(0,(cover-102)/124);
          return to3(a,b,height);
        });
        const covered=roadOnSnow(x,y)>139;
        if(last&&!covered&&!last.covered){
          const l=length;
          length+=gap(points[i-1],[x,y]);
          for(let k=0;k<widths.length-1;k++){
            const margins=k===0||k===4,streak=k===1||k===3;
            roads.shape([pts[k],pts[k+1],last.pts[k+1],last.pts[k]],margins?0xf9fcff:streak?0xd4dce3:ink,
              margins?15:streak?14:cell,
              [[widths[k]/4,length/4.2],[widths[k+1]/4,length/4.2],[widths[k+1]/4,l/4.2],[widths[k]/4,l/4.2]]);
          }
        }
        last={pts,covered};
      }
    }
    for(const road of data.roads||[]){
      const gravel=road.type==='gravel';
      const p=road.points[Math.floor(road.points.length/2)];
      // Les pistes de service d'altitude disparaissent sous le manteau neigeux.
      if(gravel&&geo.height(...p)>1730)continue;
      ribbon(road.points,road.width,gravel?0xcdc7bd:0x9ea5ae,gravel?7:13);
    }
    function within(x,y,polygon) {
      let inside=false;
      for(let j=polygon.length-1,i=0;i<polygon.length;j=i++){
        const a=polygon[j],b=polygon[i];
        if((a[1]>y)!==(b[1]>y)&&x<(b[0]-a[0])*(y-a[1])/(b[1]-a[1])+a[0])inside=!inside;
      }
      return inside;
    }
    function lamp(x,y,h=4.75){
      const p=to3(x,y),q=[p[0],p[1]+h,p[2]],r=[q[0]+.68,q[1]+.03,q[2]+.35];
      props.strut([p[0],p[1]-.1,p[2]],q,.118,0x405257,true);
      props.strut(q,r,.085,0x415055,true);
      props.block(r[0],r[1],r[2],.54,.102,.22,0x485754);
      lampLights.block(r[0],r[1]-.067,r[2],.47,.05,.19,ember,-2);
    }
    function vehicle(p,yaw,color,suv){
      function box(x,y,z,w,h,d,shade,cell=-1) {
        const co=Math.cos(yaw),si=Math.sin(yaw);
        props.block(p[0]+x*co+z*si,p[1]+y,p[2]-x*si+z*co,w,h,d,shade,cell,yaw);
      }
      const l=suv?4.47:3.88,w=suv?1.84:1.75,h=suv?1.74:1.47;
      box(0,.39,0,w,.465,l,color);
      box(0,.72,0,w*.96,.34,l*.94,color);
      box(0,.869+h*.145,.29,w*.895,h*.34,l*.59,0x3c5965);
      box(0,h-.107,.29,w*.93,.10,l*.63,color);
      for(const s of [-1,1]){
        for(const z of [-1,1]){
          box(s*w*.47,.35,z*l*.327,.235,.63,.63,0x202822);
          box(s*w*.56,.35,z*l*.327,.031,.358,.356,0x909c9c);
        }
        box(s*w*.33,.689,l*.471,.26,.121,.064,0xb35e42,-2);
        box(s*w*.35,.739,-l*.472,.30,.15,.062,0xf6e2c0,-2);
        box(s*w*.53,h*.644,-l*.196,.23,.15,.29,color);
      }
      box(0,.432,l*.501,w*.83,.14,.12,0x2d3539);
      box(0,.439,-l*.501,w*.83,.14,.12,0x283237);
    }
    const carColors=[0x697b86,0xb2b4b1,0x2b3135,0x7d222e,0x174c64,0xd1c4a4,0xe5e4d7,0x367373];
    for(const entry of data.surfaces||[]){
      const f=entry.footprint,all=[f,...entry.holes].flat();
      const p=f.reduce((a,v)=>[a[0]+v[0]/f.length,a[1]+v[1]/f.length],[0,0]);
      const lake=entry.type==='lake';
      const level=lake?Math.min(...f.map(k=>geo.height(...k)))+.16:0;
      const tris=entry.triangles||triangles(f,entry.holes).map(i=>i.map(v=>all[v]));
      for(const pts of tris)lots.shape(pts.map(k=>lake?XYZ(k[0],k[1],level):to3(...k,.32)),
        lake?0x8db7c7:0xaab3bd,lake?15:13,pts.map(k=>[k[0]/3.8,k[1]/3.8]));
      if(lake)continue;
      // Rangées sur l'axe du parking, avec une voie centrale libre.
      const edges=f.map((a,i)=>[a,f[(i+1)%f.length]]).sort((a,b)=>gap(...b)-gap(...a));
      const [a,b]=edges[0],along=gap(a,b),u=(b[0]-a[0])/along,v=(b[1]-a[1])/along;
      const pos=(i,j)=>[a[0]+u*i-v*j,a[1]+v*i+u*j];
      const bounds=f.map(([x,y])=>[(x-a[0])*u+(y-a[1])*v,(y-a[1])*u-(x-a[0])*v]);
      const low=k=>Math.min(...bounds.map(q=>q[k])),high=k=>Math.max(...bounds.map(q=>q[k]));
      for(let i=low(0)+2;i<high(0);i+=2.95){
        for(let j=low(1)+3;j<high(1)-1;j+=13){
          const [x,y]=pos(i,j);
          if(![[-1,2.4],[1,2.4],[-1,-2.4],[1,-2.4]].every(([du,dv])=>within(...pos(i+du,j+dv),f)))continue;
          if(random()<.36||bldgDistance(x,y)<4||geo.field(x-geo.x0,geo.y0-y)>100)continue;
          if(Math.abs(geo.height(...pos(i,j-2))-geo.height(...pos(i,j+2)))>.64)continue;
          vehicle(to3(x,y,.37),Math.atan2(v,u)+(random()<.45?Math.PI:0),pick(carColors),random()>.55);
        }
      }
      for(const [a,b] of edges.slice(0,4))if(gap(a,b)>17)lamp(...a);
    }
    function bldgDistance(x,y){
      let d=99;
      for(const building of data.buildings||[]){
        const f=building.footprint;
        if(within(x,y,f))return 0;
        for(let i=0;i<f.length;i++)d=Math.min(d,gap(f[i],[x,y]));
      }
      return d;
    }
    for(const wall of data.walls||[]){
      const points=wall.points;
      for(let j=1;j<points.length;j++){
        const a=points[j-1],b=points[j],count=Math.max(1,Math.ceil(gap(a,b)/1.82));
        let p=to3(...a,.35);
        for(let i=1;i<=count;i++){
          const t=i/count,k=[m(a[0],b[0],t),m(a[1],b[1],t)];
          const q=to3(...k,.35);
          props.strut([p[0],p[1]+.05,p[2]],[q[0],q[1]+.05,q[2]],.78,0xb1a78f,false,4,.46);
          props.strut([p[0],p[1]+.45,p[2]],[q[0],q[1]+.45,q[2]],.13,snow,false,15,.53);
          p=q;
        }
      }
    }
    roads.build(district,ground,'D30, routes et chemins du plateau');
    lots.build(district,ground,'Parkings du plateau');
    props.build(district,surface,'Mâts d’éclairage et véhicules');
    lampLights.build(district,surface,'Lanternes');

    const trackwork=batch();
    for(const rail of data.rail||[]){
      const points=rail.points, distance=points.reduce((d,p,i)=>i?d+gap(p,points[i-1]):0,0);
      if(distance<3)continue;
      let previous=null;
      for(let i=1;i<points.length;i++){
        const [x0,y0,z0]=points[i-1],[x1,y1,z1]=points[i],span=gap(points[i-1],points[i]),knots=Math.ceil(span/2.5);
        if(knots<1)continue;
        const ux=(y1-y0)/span,uy=(x0-x1)/span;
        for(let j=i===1?0:1;j<=knots;j++){
          const t=j/knots,x=m(x0,x1,t),y=m(y0,y1,t);
          const h=geo.height(x,y),z=m(z0,z1,t),rise=z-h;
          // La partie ouverte longe une falaise. Les points sont cotés en NGF.
          const clearance=rise< -3.2?z+.11:Math.max(h+.15,z+.14);
          const railAt=d=>XYZ(x+d*ux,y+d*uy,clearance);
          const shoulders=[railAt(-.52),railAt(.52)];
          if(previous){
            for(const side of [0,1]){
              const a=previous[side],b=shoulders[side];
              trackwork.strut(a,b,.096,0x514b43,false,-1,.088);
              const sign=side===0?-1:1;
              trackwork.strut([a[0]+sign*ux*.19,a[1]-.18,a[2]-sign*uy*.19],
                              [b[0]+sign*ux*.19,b[1]-.18,b[2]-sign*uy*.19],
                              .095,0x51534d,false,-1,.10);
            }
            if(j%2===0)trackwork.strut(railAt(-.83),railAt(.83),.071,0x5a4b41,false,2,.19);
          }
          if(j%4===0&&rise>1&&rise<11.2){
            const q=XYZ(x,y,h-.05),p=XYZ(x,y,clearance-.15);
            trackwork.strut(q,p,.88,0xb0a99b,false,4,.85);
          }
          previous=shoulders;
        }
      }
    }
    trackwork.build(district,surface,'Voie historique de Saint-Hilaire à Montfort');

    // Les cinq téléskis suivent les axes cartographiés. Les supports manquants
    // sont espacés suivant la longueur de la ligne et le profil du terrain.
    const lifts=[], gear=group('Téléskis de Saint-Hilaire');
    const galvanized=0xa9b3b0,steel=0x5b7376,darkSteel=0x434d50,orange=0xe17a34;
    const cableMaterial=new T.LineBasicMaterial({color:0x344047});
    const movementMaterial=new T.MeshStandardMaterial({vertexColors:true,roughness:.71});
    const fleet=batch();
    fleet.strut([0,0,0],[0,-1.62,-.25],.056,galvanized,true);
    fleet.strut([0,-1.62,-.25],[0,-2.14,-.28],.059,steel,true);
    fleet.primitive(tube,0,-2.15,-.29,.257,.069,.257,0xb97f49);
    const platter=fleet.geometry();

    function oneLift(lift){
      const path=lift.points,far=path.at(-1),start=path[0];
      if(path.length<2||gap(start,far)<3)return;
      const yaw=Math.atan2(far[0]-start[0],start[1]-far[1]);
      const vx=Math.cos(yaw),vz=-Math.sin(yaw);
      const offset=.692;
      const build=batch();
      function terminal(a,yaw,upper){
        const h=upper?4.37:4.69;
        const [x,y,z]=to3(...a),dx=Math.sin(yaw),dz=Math.cos(yaw),nx=Math.cos(yaw),nz=-Math.sin(yaw);
        const turn=(u,v,q)=>[x+nx*u+dx*v,y+q,z+nz*u+dz*v];
        const box=(u,v,q,a,b,c,k,t=-1)=>build.block(...turn(u,v,q),a,b,c,k,t,yaw);
        const p=turn(0,0,0);
        const support=turn(0,-.17,h);
        build.strut(turn(0,.35,-.3),support,.234,galvanized,true);
        build.strut(turn(-.79,-.56,.11),turn(-.16,-.02,h-.273),.139,steel,true);
        build.strut(turn(.77,-.56,.11),turn(.16,-.02,h-.273),.139,steel,true);
        box(0,.27,.54,.69,1.1,.68,orange);
        box(0,-.21,h-.04,2.1,.215,1.03,darkSteel);
        box(0,-.23,h+.20,1.82,.16,1.01,galvanized);
        build.primitive(tube,...turn(0,.11,h+.075),2*offset,.122,2*offset,steel);
        box(-.91,-.33,1.38,.33,.79,.53,steel);
        if(!upper){
          sign(gear,turn(1.33,-.80,2.27),2.72,.54,lift.name,yaw,0x3f6474);
          sign(gear,turn(1.33,-.86,2.27),2.72,.54,lift.name,yaw+Math.PI,0x3f6474);
          for(const s of [-1,1])for(let i=0;i<6;i++){
            const along=-1.85-i*1.98;
            const u=1.36*s,p=turn(u,along,0);
            const ground=geo.height(p[0]+geo.x0,geo.y0-p[2]);
            build.strut([p[0],ground-.07,p[2]],[p[0],ground+.81,p[2]],.071,i%2?0xe8a349:0xd9d4af,true);
          }
        }
        return [p[0],y+h,p[2]];
      }
      const support=[{p:terminal(start,yaw,false)}];
      for(const [j,a] of path.entries()){
        if(j===0)continue;
        const b=path[j-1],length=gap(a,b);
        const sections=Math.max(1,Math.round(length/56));
        for(let k=1;k<=sections;k++){
          if(k===sections&&j===path.length-1)continue;
          const t=k/sections,g=to3(m(b[0],a[0],t),m(b[1],a[1],t));
          if(Math.hypot(g[0]-support.at(-1).p[0],g[2]-support.at(-1).p[2])<10||gap([g[0]+geo.x0,geo.y0-g[2]],far)<8)continue;
          support.push({p:[g[0],g[1]+4.7,g[2]],base:g});
        }
      }
      support.push({p:terminal(far,yaw+Math.PI,true)});
      function sag(a,b){return Math.min(.96,Math.hypot(a[0]-b[0],a[2]-b[2])*.008)}
      for(let i=0;i<2;i++)for(let j=1;j<support.length;j++){
        const a=support[j-1],b=support[j],lower=sag(a.p,b.p);
        let missing=0;
        for(let k=1;k<14;k++){
          const t=k/14,x=m(a.p[0],b.p[0],t)+geo.x0,y=geo.y0-m(a.p[2],b.p[2],t);
          missing=Math.max(missing,geo.height(x,y)+2.58-(m(a.p[1],b.p[1],t)-4*lower*t*(1-t)));
        }
        if(a.base)a.p[1]+=missing*(b.base?.52:.94);
        if(b.base)b.p[1]+=missing*(a.base?.52:.94);
      }
      for(const {base,p} of support){
        if(!base)continue;
        build.block(base[0],base[1]-.14,base[2],.80,.61,.88,0xa9a59a,4,yaw);
        build.strut(base,p,.229,galvanized,true);
        const f=[p[0]-vx*(offset+.34),p[1]-.14,p[2]-vz*(offset+.34)];
        const g=[p[0]+vx*(offset+.34),p[1]-.14,p[2]+vz*(offset+.34)];
        build.strut(f,g,.14,steel);
        for(const s of [-1,1]){
          const x=p[0]+vx*s*offset,z=p[2]+vz*s*offset;
          build.block(x,p[1]-.14,z,.262,.241,.75,steel,-1,yaw);
          for(const dx of [-.22,.22])
            build.block(x+Math.sin(yaw)*dx,p[1]-.062,z+Math.cos(yaw)*dx,.212,.226,.194,darkSteel,-1,yaw);
        }
        build.strut([p[0]+.27,base[1]+.63,p[2]], [p[0]+.27,p[1]-.48,p[2]],.071,steel,true);
        for(let h=1.5;h<p[1]-base[1]-.42;h+=.31)
          build.strut([p[0]+.062,base[1]+h,p[2]],[p[0]+.303,base[1]+h,p[2]],.048,steel,true);
        build.block(p[0],base[1]+.706,p[2],.73,1.45,.73,orange,-1,yaw);
      }
      const centerLine=[],lengths=[0];
      for(let j=1;j<support.length;j++){
        const a=support[j-1].p,b=support[j].p,span=Math.hypot(a[0]-b[0],a[2]-b[2]),n=Math.max(3,Math.ceil(span/5.5));
        const dip=sag(a,b);
        for(let k=j===1?0:1;k<=n;k++){
          const t=k/n,p=[m(a[0],b[0],t),m(a[1],b[1],t)-4*dip*t*(1-t),m(a[2],b[2],t)];
          if(centerLine.length){
            const q=centerLine.at(-1);
            lengths.push(lengths.at(-1)+Math.hypot(p[0]-q[0],p[2]-q[2],p[1]-q[1]));
          }
          centerLine.push(p);
        }
      }
      const cables=group(lift.name+' • câbles');
      for(const s of [-1,1]){
        const curve=new T.BufferGeometry();
        curve.setAttribute('position',new T.Float32BufferAttribute(centerLine.flatMap(([x,y,z])=>[x+vx*s*offset,y,z+vz*s*offset]),3));
        cables.add(new T.Line(curve,cableMaterial));
      }
      build.build(gear,surface,'Téléski '+lift.name,true);
      const length=lengths.at(-1),count=Math.max(2,Math.floor(2*length/19.4));
      const vehicle = new T.InstancedMesh(platter,movementMaterial,count);
      vehicle.name='Perches • '+lift.name;
      vehicle.instanceMatrix.setUsage(T.DynamicDrawUsage);
      vehicle.boundingSphere=new T.Sphere().setFromPoints(centerLine.map(p=>new T.Vector3(...p)));
      vehicle.boundingSphere.radius+=3.5;
      gear.add(vehicle);
      lifts.push({vehicle,count,length,lengths,centerLine,yaw,speed:2.48,offset,vx,vz});
    }
    for(const lift of geo.lifts||[])oneLift(lift);
    const unit=new T.Vector3(1,1,1),pitch=new T.Euler(),chair=new T.Quaternion(),seat=new T.Vector3();
    function update(time,camera,weather){
      lamps.value=weather==='night'?1.56:weather==='sunset'?.61:.10;
      for(const {node,trim,x,z} of neighborhoods){
        const d=Math.hypot(camera.position.x-x,camera.position.z-z);
        node.visible=d<4800;
        if(trim)trim.visible=d<540;
      }
      for(const lift of lifts){
        const {vehicle,count,length,lengths,centerLine,yaw,speed,offset,vx,vz}=lift;
        const cycle=length*2+Math.PI*offset*2;
        for(let i=0;i<count;i++){
          const travel=(time*speed+i*cycle/count)%cycle,half=cycle*.5;
          const reversed=travel>=half,u=travel%half;
          let dx=0,dz=0,d=reversed?length-u:u,heading=yaw+(reversed?Math.PI:0);
          if(u<length){
            const s=reversed?-1:1;
            dx=vx*s*offset;dz=vz*s*offset;
          }else{
            const theta=(u-length)/offset,sign=reversed?-1:1;
            const sy=Math.sin(yaw),cy=Math.cos(yaw);
            dx=sign*offset*(vx*Math.cos(theta)+sy*Math.sin(theta));
            dz=sign*offset*(vz*Math.cos(theta)+cy*Math.sin(theta));
            heading+=theta;
            d=reversed?0:length;
          }
          d=clip(d,0,length);
          let l=0,h=lengths.length-1;
          while(h-l>1){
            const mid=(h+l)>>1;
            if(lengths[mid]<d)l=mid;else h=mid;
          }
          const q=centerLine[l],p=centerLine[h],t=(d-lengths[l])/Math.max(.00001,lengths[h]-lengths[l]);
          chair.setFromEuler(pitch.set(0,heading,Math.sin(.19*time+.37*i)*.013));
          seat.set(m(q[0],p[0],t)+dx,m(q[1],p[1],t)-.025,m(q[2],p[2],t)+dz);
          vehicle.setMatrixAt(i,transform.compose(seat,chair,unit));
        }
        vehicle.instanceMatrix.needsUpdate=true;
      }
    }
    update(0,{position:{x:0,z:0}},'day');
    cube.dispose();tube.dispose();
    return {update};
  };
})(window);
