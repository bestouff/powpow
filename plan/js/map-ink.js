(()=>{
'use strict';
// Screen-sized strokes retain projected depth and share the terrain's depth buffer.
window.mapInk=function(T,camera,terrain){
 const scene=new T.Scene(),geometry=new T.BufferGeometry(),color=new T.Color();
 const viewport=new T.Vector2(),ray=new T.Raycaster(),point=new T.Vector3(),hits=[];
 const material=new T.ShaderMaterial({
  transparent:true,depthTest:true,depthWrite:false,side:T.DoubleSide,
  uniforms:{viewport:{value:viewport}},
  vertexShader:`
   attribute vec4 ink,shape;
   uniform vec2 viewport;
   varying vec4 tint,stroke;
   void main(){
    tint=ink;stroke=shape;
    gl_Position=vec4(position.x/viewport.x*2.-1.,1.-position.y/viewport.y*2.,position.z,1.);
   }`,
  fragmentShader:`
   varying vec4 tint,stroke;
   void main(){
    float end=max(max(-stroke.x,stroke.x-stroke.w),0.);
    float distance=length(vec2(end,stroke.y));
    float alpha=1.-smoothstep(max(0.,stroke.z-.8),stroke.z,distance);
    if(alpha<=0.)discard;
    gl_FragColor=vec4(tint.rgb,tint.a*alpha);
   }`
 });
 const mesh=new T.Mesh(geometry,material);mesh.frustumCulled=false;scene.add(mesh);
 let buffer,count=0,rgba=[1,1,1,1];
 function reserve(vertices){
  if(buffer&&vertices<=buffer.count)return;
  const data=new Float32Array(Math.max(vertices,buffer?buffer.count*2:4096)*11);
  if(buffer){data.set(buffer.array);geometry.dispose()}
  buffer=new T.InterleavedBuffer(data,11).setUsage(T.DynamicDrawUsage);
  geometry.setAttribute('position',new T.InterleavedBufferAttribute(buffer,3,0));
  geometry.setAttribute('ink',new T.InterleavedBufferAttribute(buffer,4,3));
  geometry.setAttribute('shape',new T.InterleavedBufferAttribute(buffer,4,7));
 }
 function tint(css,alpha=1){
  let opacity=1;
  if(/^#[\da-f]{4}$|^#[\da-f]{8}$/i.test(css)){
   const short=css.length===5;
   opacity=parseInt(short?css.at(-1).repeat(2):css.slice(-2),16)/255;
   css=css.slice(0,short?4:7);
  }
  color.set(css).convertLinearToSRGB();rgba=[color.r,color.g,color.b,alpha*opacity];
 }
 function segment(a,b,radius){
  const dx=b[0]-a[0],dy=b[1]-a[1],length=Math.hypot(dx,dy);
  const ux=length?dx/length:1,uy=length?dy/length:0;
  reserve(count+6);
  for(const [end,side] of [[0,-1],[1,-1],[1,1],[0,-1],[1,1],[0,1]]){
   const along=end?length+radius:-radius,across=side*radius;
   buffer.array.set([
    a[0]+ux*along-uy*across,a[1]+uy*along+ux*across,end?b[2]:a[2],
    ...rgba,along,across,radius,length
   ],count++*11);
  }
 }
 const inFront=p=>p[2]>-1&&p[2]<1;
 function line(points,css,width,dash=[],alpha=1){
  tint(css,alpha);let distance=0;
  const period=dash.length?dash[0]+dash[1]:0;
  for(let i=1;i<points.length;i++){
   const a=points[i-1],b=points[i],length=Math.hypot(b[0]-a[0],b[1]-a[1]);
   if(inFront(a)&&inFront(b)){
    if(!period)segment(a,b,width/2);
    else for(let start=-distance%period;start<length;start+=period){
     const from=Math.max(0,start),to=Math.min(length,start+dash[0]);
     if(to<=from)continue;
     const at=d=>a.map((v,j)=>v+(b[j]-v)*d/length);
     segment(at(from),at(to),width/2);
    }
   }
   distance+=length;
  }
 }
 // Labels and picking use the same terrain meshes, including the current LOD.
 function visible(p){
  if(!inFront(p))return false;
  const x=p[0]/viewport.x*2-1,y=1-p[1]/viewport.y*2;
  point.set(x,y,p[2]).unproject(camera);
  ray.setFromCamera({x,y},camera);ray.far=camera.position.distanceTo(point)-.05;
  hits.length=0;ray.intersectObjects(terrain,false,hits);
  return hits.length===0;
 }
 return {
  begin(w,h){viewport.set(w,h);count=0},line,visible,
  render(renderer){
   if(!count)return;
   geometry.setDrawRange(0,count);buffer.needsUpdate=true;
   const clear=renderer.autoClear;renderer.autoClear=false;
   try{renderer.render(scene,camera)}finally{renderer.autoClear=clear}
  }
 };
};
})();
