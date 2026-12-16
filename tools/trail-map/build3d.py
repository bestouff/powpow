import json, math, base64, struct
from pathlib import Path
from PIL import Image
HERE = Path(__file__).resolve().parent
STATIC = HERE.parent.parent / 'static'
D=json.loads((HERE / 'terrain3d.json').read_text(encoding='utf-8'))
PV=D['pv']  # colonne-major (three.js)
VW,VH=1600,1000
def proj(x,y,z):
    e=PV; X=e[0]*x+e[4]*y+e[8]*z+e[12]; Y=e[1]*x+e[5]*y+e[9]*z+e[13]; W=e[3]*x+e[7]*y+e[11]*z+e[15]
    return ((X/W+1)/2*VW, (1-Y/W)/2*VH)
runs=[dict(kind='run',name=r['name'],diff=r['difficulty'],p3=r['pts']) for r in D['runs']]
lifts=[dict(kind='lift',name=l['name'],diff=None,p3=l['pts']) for l in D['lifts']]
items=runs+lifts
for it in items: it['p2']=[proj(*p) for p in it['p3']]
allp=[p for it in items for p in it['p2']]
minx=min(p[0] for p in allp); maxx=max(p[0] for p in allp); miny=min(p[1] for p in allp); maxy=max(p[1] for p in allp)
W=640; pad=dict(l=24,r=30,t=66,b=62)
s=(W-pad['l']-pad['r'])/(maxx-minx); H=round((maxy-miny)*s+pad['t']+pad['b'])
crop=(minx-pad['l']/s, miny-pad['t']/s, W/s, H/s)   # en px CSS de la vue 1600x1000
f=lambda p:(round((p[0]-crop[0])*s,2),round((p[1]-crop[1])*s,2))
def path(pts):
    q=[(round(x),round(y)) for x,y in (f(p) for p in pts)]
    q=[p for i,p in enumerate(q) if i==0 or p!=q[i-1]]
    return 'M'+'L'.join(f'{x} {y}' for x,y in q)
def along(q,t):
    L=[0]
    for a,b in zip(q,q[1:]): L.append(L[-1]+math.dist(a,b))
    target=L[-1]*t
    for i in range(1,len(q)):
        if L[i]>=target:
            u=(target-L[i-1])/((L[i]-L[i-1]) or 1); a,b=q[i-1],q[i]
            return (round(a[0]+(b[0]-a[0])*u,1),round(a[1]+(b[1]-a[1])*u,1))
    return q[-1]
TAG={'Sauzet':(.28,0,-21),'Ruches':(.5,-6,-21),'Bois Bossu':(.42,-14,-22),'École':(.45,-40,0),'Pierre Dorée':(.3,-12,-56)}
out=[]
for it in items:
    q=[f(p) for p in it['p2']]
    o=dict(kind=it['kind'],name=it['name'],diff=it['diff'],d=path(it['p2']))
    if it['kind']=='run': o['dot_t']=.5; o['dot']=along(q,.5)
    else:
        o['dot_t']=.14; o['dot']=along(q,.14)
        t,dx,dy=TAG.get(it['name'],(.5,0,-16)); a=along(q,t); o['tag']=[t,dx,dy]; o['label']=(round(a[0]+dx,1),round(a[1]+dy,1))
    out.append(o)
top=f(proj(*D['top'])); front=f(proj(*D['front']))
# Image : zone de découpe élargie pour que la rotation reste sur l'image
k=2  # facteur pixel de la capture
shot=Image.open(HERE / 'terrain.png').convert('RGB')
ext=[crop[0]-crop[2]*.16, crop[1]-crop[3]*.14, crop[2]*1.32, crop[3]*1.28]
ext[0]=max(0,ext[0]); ext[1]=max(0,ext[1]); ext[2]=min(VW-ext[0],ext[2]); ext[3]=min(VH-ext[1],ext[3])
part=shot.crop((round(ext[0]*k),round(ext[1]*k),round((ext[0]+ext[2])*k),round((ext[1]+ext[3])*k)))
TW=1600; img=part.resize((TW,round(TW*part.height/part.width)),Image.LANCZOS)
img.save(STATIC / 'trail-map.webp','WEBP',quality=60,method=6)
# Position du cadre (crop) dans l'image élargie, en % pour le CSS de l'image fixe
img_css=dict(width=ext[2]/crop[2]*100, height=ext[3]/crop[3]*100, left=(ext[0]-crop[0])/crop[2]*100, top=(ext[1]-crop[1])/crop[3]*100)
(HERE / 'svgdata.json').write_text(json.dumps(dict(W=W,H=H,items=out,top=top,front=front,alt=dict(top=round(D['top'][1]),front=round(D['front'][1])),img=img_css),ensure_ascii=False), encoding='utf-8')
# Données 3D pour le moteur
h=D['h']; hmin=D['hmin']
hq=[max(0,min(65535,round((v-hmin)*10))) for v in h]
hb=base64.b64encode(struct.pack('<%dH'%len(hq),*hq)).decode()
three=dict(pv=[round(v,7) for v in PV], view=[VW,VH], crop=[round(c,3) for c in crop], ext=[round(c,3) for c in ext], scale=s,
           box=[round(v,2) for v in D['box']], nx=D['NX'], nz=D['NZ'], hmin=round(hmin,2), h=hb,
           items=[dict(p=[[round(c,1) for c in p] for p in it['p3']], dot=o['dot_t'], tag=o.get('tag')) for it,o in zip(items,out)],
           top=D['top'], front=D['front'])
data=json.dumps(three,separators=(',',':'))
(HERE / 'trail-3d-data.json').write_text(data, encoding='utf-8')
(STATIC / 'trail-3d.js').write_text((HERE / 'trail-3d.src.js').read_text(encoding='utf-8').replace('__DATA__',data), encoding='utf-8')
print('W,H',W,H,'img',img.size,(STATIC / 'trail-map.webp').stat().st_size//1024,'Ko','data',len(data)//1024,'Ko', 'img_css',{k:round(v,2) for k,v in img_css.items()})
