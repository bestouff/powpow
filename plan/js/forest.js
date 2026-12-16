/* Forêt de Saint-Hilaire. Les maillages Blender sont chargés par forest-data.js. */
(function(G){
  'use strict';
  const world = G;
  const TREE_RADIUS = 4.65;
  const CELL = 11;
  const SECTION = 56;
  const DEPTH = 575;

  function array(Type, str) {
    const raw = atob(str);
    const bytes = new Uint8Array(raw.length);
    for(let i=0;i<raw.length;i++)bytes[i]=raw.charCodeAt(i);
    return new Type(bytes.buffer);
  }

  function makeGeometries(T, models) {
    return models.map(levels=>levels.map(model=>{
      const g = new T.BufferGeometry();
      const p = array(Int16Array, model.positions);
      const n = array(Int8Array, model.normals);
      const c = array(Uint8Array, model.colors);
      g.setAttribute('position', new T.BufferAttribute(Float32Array.from(p, v=>v/1024), 3));
      g.setAttribute('normal', new T.BufferAttribute(n, 3, true));
      g.setAttribute('color', new T.BufferAttribute(c, 3, true));
      g.setIndex(new T.BufferAttribute(array(Uint16Array, model.indices), 1));
      g.computeBoundingSphere();
      return g;
    }));
  }
 G.woodland=function(T,scene,geo){
  const models=makeGeometries(T,world.OrsazForestMeshes);
  const wood=new T.MeshStandardMaterial({vertexColors:true,roughness:.92});
  const texture=new T.TextureLoader().load(world.OrsazForestBillboards);
  texture.colorSpace=T.SRGBColorSpace;
  const bill=new T.MeshBasicMaterial({map:texture,alphaTest:.28,side:T.DoubleSide});
  bill.onBeforeCompile=s=>{
   s.vertexShader='attribute vec3 extra;\n'+s.vertexShader.replace('#include <begin_vertex>',`
    vec3 eye=cameraPosition-position;
    float dst=length(eye);
    vec3 wing=normalize(vec3(eye.z,0.,-eye.x));
    float size=extra.z*smoothstep(42.,65.,dst);
    vec3 transformed=position+wing*extra.x*size+vec3(0.,size*extra.y,0.);
   `);
  };
  const boxes=[];
  for(const b of [...geo.station.buildings,...(geo.station.surfaces||[])]){
   const x=b.footprint.map(q=>q[0]-geo.x0),z=b.footprint.map(q=>geo.y0-q[1]);
   boxes.push([Math.min(...x)-3,Math.max(...x)+3,Math.min(...z)-3,Math.max(...z)+3]);
  }
  let seed=812345;
  const rand=()=>((seed=Math.imul(seed,1664525)+1013904223|0)>>>0)/4294967296;
  const batches=[],pool=[];
  for(let j=0;j<20;j++)for(let i=0;i<24;i++){
   const x0=i*250-3000,z0=j*250-3000;
   const near=boxes.filter(([a,b,c,d])=>a<x0+250&&b>x0&&c<z0+250&&d>z0);
   const p=[],uv=[],extra=[],idx=[],trees=[];
   for(let z=z0;z<z0+249;z+=7)for(let x=x0;x<x0+249;x+=7){
    const u=x+rand()*6,v=z+rand()*6;
    const h=geo.canopy[Math.floor((u+3000)/5)+1200*Math.floor((v+3000)/5)]*.25;
    if(h<3.6||geo.field(u,v)>26||near.some(([a,b,c,d])=>u>a&&u<b&&v>c&&v<d)||rand()<.13)continue;
    const y=geo.at(u,v)-.58;if(y<570+rand()*120)continue;
    // Les retours au pied des falaises calcaires ne sont pas des arbres.
    if(Math.hypot(geo.at(u+3,v)-geo.at(u-3,v),geo.at(u,v+3)-geo.at(u,v-3))>7.5)continue;const sz=Math.min(24,h)*(.74+rand()*.36),id=(rand()*3.32)|0;
    const k=p.length/3,low=id/4+.001,high=low+.248;
    for(let n=0;n<4;n++)p.push(u,y-1,v);
    uv.push(low,0,high,0,high,1,low,1);
    extra.push(-.41,0,sz,.41,0,sz,.41,1,sz,-.41,1,sz);
    idx.push(k,k+1,k+2,k,k+2,k+3);
    trees.push({x:u,y,z:v,id,sz,yaw:rand()*6.28});
   }
   if(!idx.length)continue;
   const geometry=new T.BufferGeometry();
   geometry.setAttribute('position',new T.Float32BufferAttribute(p,3));
   geometry.setAttribute('extra',new T.Float32BufferAttribute(extra,3));
   geometry.setAttribute('uv',new T.Float32BufferAttribute(uv,2));
   geometry.setIndex(idx);geometry.computeBoundingSphere();geometry.boundingSphere.radius+=30;
   const mesh=new T.Mesh(geometry,bill);scene.add(mesh);
   batches.push({x:x0+125,z:z0+125,trees,mesh});
  }
  const obj=new T.Object3D();
  for(let i=0;i<12;i++){
   const tier=i%3,shape=models[Math.floor(i/3)][tier];
   shape.computeBoundingBox();
   const h=shape.boundingBox.max.y;
   const mesh=new T.InstancedMesh(shape,wood,[10,32,144][tier]);
   mesh.count=0;mesh.receiveShadow=mesh.frustumCulled=false;mesh.castShadow=tier===0;
   scene.add(mesh);pool.push({mesh,h});
  }
  let last='';
  return (cam,weather,map)=>{
   if(last!==weather){bill.color.setScalar({day:1.04,sunset:.86,night:.24,snow:.92}[weather]);last=weather}
   for(const p of pool)p.mesh.count=0;
   const v=cam.position;
   for(const b of batches){
    const r=(v.x-b.x)**2+(v.z-b.z)**2;
    b.mesh.visible=r<(map?4900:1740)**2;
    if(r>260*260)continue;
    for(const t of b.trees){
     const dist=(t.x-v.x)**2+(t.z-v.z)**2+(t.y-v.y)**2;
     if(dist>64**2)continue;
     const tier=dist<15**2?0:dist<30**2?1:2;
     const {mesh,h}=pool[t.id*3+tier];if(mesh.count>=mesh.instanceMatrix.count)continue;
     obj.position.set(t.x,t.y,t.z);obj.rotation.y=t.yaw;obj.scale.setScalar(t.sz/h);obj.updateMatrix();
     mesh.setMatrixAt(mesh.count++,obj.matrix);
    }
   }
   for(const p of pool)if(p.mesh.count)p.mesh.instanceMatrix.needsUpdate=true;
  };
 };
})(window);
