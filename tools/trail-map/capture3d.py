import argparse, asyncio, json
from pathlib import Path
from playwright.async_api import async_playwright
HERE = Path(__file__).resolve().parent
async def main(args):
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path=args.browser, args=['--use-angle=swiftshader','--enable-unsafe-swiftshader','--ignore-gpu-blocklist'])
        pg = await (await b.new_context(viewport={'width':1600,'height':1000},device_scale_factor=2)).new_page()
        await pg.goto(args.url); await pg.wait_for_selector('#boot', state='detached', timeout=150000)
        await pg.add_style_tag(content='#ui,#plan{visibility:hidden!important}')
        await pg.wait_for_timeout(7000)
        await pg.screenshot(path=HERE / 'terrain.png')
        data = await pg.evaluate("""()=>{
          const {view,geo}=probe, cam=view.camera;
          const PV=new THREE.Matrix4().multiplyMatrices(cam.projectionMatrix,cam.matrixWorldInverse);
          const xs=[],zs=[];
          for(const r of geo.runs)for(const n of r.nodes){xs.push(n.x);zs.push(n.z)}
          for(const l of geo.lifts)for(const [x,y] of l.points){xs.push(x-geo.x0);zs.push(geo.y0-y)}
          const m=420, x0=Math.min(...xs)-m, x1=Math.max(...xs)+m, z0=Math.min(...zs)-m, z1=Math.max(...zs)+m;
          const NX=161, NZ=Math.round(NX*(z1-z0)/(x1-x0))|1;
          const h=[];let hmin=1e9,hmax=-1e9;
          for(let j=0;j<NZ;j++)for(let i=0;i<NX;i++){const v=geo.at(x0+(x1-x0)*i/(NX-1),z0+(z1-z0)*j/(NZ-1));h.push(v);hmin=Math.min(hmin,v);hmax=Math.max(hmax,v)}
          const q=v=>+v.toFixed(1);
          return {pv:PV.elements,cam:{pos:cam.position.toArray(),fov:cam.fov,aspect:cam.aspect,up:cam.up.toArray(),
              look:new THREE.Vector3(0,0,-1).applyQuaternion(cam.quaternion).toArray()},
            box:[x0,x1,z0,z1],NX,NZ,hmin,hmax,h,
            runs:geo.runs.map(r=>({name:r.name,difficulty:r.difficulty,pts:r.nodes.filter((p,j)=>j%3===0||p===r.nodes.at(-1)).map(p=>[q(p.x),q(p.h+1.5),q(p.z)])})),
            lifts:geo.lifts.map(l=>({name:l.name,pts:l.points.map(([x,y])=>[q(x-geo.x0),q(geo.height(x,y)+3),q(geo.y0-y)])})),
            top:(()=>{const [x,y]=geo.lifts.find(l=>/Sauzet/.test(l.name)).points.at(-1);return [q(x-geo.x0),q(geo.height(x,y)),q(geo.y0-y)]})(),
            front:(()=>{const [x,y]=geo.station.places['Front de neige'];return [q(x-geo.x0),q(geo.height(x,y)),q(geo.y0-y)]})()};
        }""")
        (HERE / 'terrain3d.json').write_text(json.dumps(data), encoding='utf-8')
        print(data['box'], data['NX'], data['NZ'], round(data['hmin']), round(data['hmax']), data['cam'])
        await b.close()
if __name__ == '__main__':
    parser = argparse.ArgumentParser(description='Capture the terrain and camera of the bundled game.')
    parser.add_argument('--url', default='http://127.0.0.1:8765/?qa')
    parser.add_argument('--browser', help='Chromium executable; defaults to Playwright\'s installed Chromium')
    asyncio.run(main(parser.parse_args()))
