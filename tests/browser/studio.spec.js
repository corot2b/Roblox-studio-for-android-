import { test, expect } from '@playwright/test';
import { PNG } from 'pngjs';

async function clickControl(page, name) {
  await page.waitForFunction(name => JSON.parse(window.studio.controls_json())[name], name);
  const [x0,y0,x1,y1] = await page.evaluate(name=>JSON.parse(window.studio.controls_json())[name],name);
  await page.mouse.click((x0+x1)/2,(y0+y1)/2);
}

test('real Rust controls edit, undo and render geometry at desktop and phone sizes', async ({page}) => {
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  await page.setViewportSize({width:1440,height:900});
  await page.goto('/');
  await page.waitForFunction(()=>window.studioReady===true);
  await expect(page.locator('#loading')).toBeHidden();
  await clickControl(page,'Cube');
  await expect.poll(()=>page.evaluate(()=>Object.keys(JSON.parse(window.studio.inspect_scene()).objects).length)).toBe(1);
  await clickControl(page,'Undo');
  await expect.poll(()=>page.evaluate(()=>Object.keys(JSON.parse(window.studio.inspect_scene()).objects).length)).toBe(0);
  await clickControl(page,'Redo');
  await expect.poll(()=>page.evaluate(()=>Object.keys(JSON.parse(window.studio.inspect_scene()).objects).length)).toBe(1);
  await clickControl(page,'Object 1');
  await clickControl(page,'Move axes');
  await page.waitForFunction(()=>JSON.parse(window.studio.controls_json())['Move Y']);
  const axis=await page.evaluate(()=>JSON.parse(window.studio.controls_json())['Move Y']);
  const x=(axis[0]+axis[2])/2, y=(axis[1]+axis[3])/2;
  await page.mouse.move(x,y);
  await page.mouse.down();
  await page.mouse.move(x,y-50,{steps:10});
  await page.mouse.up();
  await expect.poll(()=>page.evaluate(()=>JSON.parse(window.studio.inspect_scene()).objects['1'].transform.position[1])).toBeGreaterThan(0);
  await clickControl(page,'Undo');
  await expect.poll(()=>page.evaluate(()=>JSON.parse(window.studio.inspect_scene()).objects['1'].transform.position[1])).toBe(0);
  await clickControl(page,'Orbit camera');
  await clickControl(page,'Block character');
  await expect.poll(()=>page.evaluate(()=>Object.keys(JSON.parse(window.studio.inspect_scene()).objects).length)).toBe(8);
  const validation = await page.evaluate(async()=>{
    const mod=await import('/pkg/studio_editor.js');
    let rejected=false;
    try { mod.validate_project_json('{"format_version":999}'); } catch { rejected=true; }
    const project=JSON.parse(window.studio.inspect_scene());
    project.objects['1'].transform.scale=[4,4,4];
    project.objects['1'].material.color=[0.85,0.16,0.12];
    project.tracks=[{object:1,keys:[{time:0,transform:project.objects['1'].transform},{time:2,transform:{...project.objects['1'].transform,position:[6,0,0]}}]}];
    window.studio.load_project_json(JSON.stringify(project));
    window.studio.set_time(1);
    const midpoint=JSON.parse(window.studio.sample_transform(1,1)).position[0];
    window.studio.set_time(0);
    return {rejected,midpoint};
  });
  expect(validation).toEqual({rejected:true,midpoint:3});
  // Requesting a screenshot waits for a browser frame, not an invented success flag.
  await page.screenshot({path:'test-results/studio-desktop.png'});
  const image=PNG.sync.read(await page.screenshot());
  expect(image.data[(10*image.width+1000)*4], 'toolbar must retain the dark theme').toBeLessThan(70);
  let colored=0;
  for(let y=160;y<650;y++)for(let x=300;x<1100;x++){
    const i=(y*image.width+x)*4;
    if(image.data[i]>image.data[i+1]+40 && image.data[i]>image.data[i+2]+40)colored++;
  }
  expect(colored,'GPU viewport must contain actual red object pixels').toBeGreaterThan(200);
  for (const [width,height] of [[1024,768],[768,1024],[390,844],[844,390]]) {
    await page.setViewportSize({width,height});
    await page.waitForFunction(()=>{
      const canvas=document.getElementById('studio');
      return Math.abs(canvas.width-innerWidth*devicePixelRatio)<2 && Math.abs(canvas.height-innerHeight*devicePixelRatio)<2;
    });
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))));
    await page.screenshot({path:`test-results/studio-${width}.png`});
    if(width===390){
      const phone=PNG.sync.read(await page.screenshot());
      const i=(120*phone.width+150)*4;
      expect(phone.data[i]+phone.data[i+1]+phone.data[i+2], 'wrapped phone toolbar must be painted after resize').toBeGreaterThan(35);
    }
    expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true);
  }
  // Persisted local work survives a browser reload.
  await expect.poll(()=>page.evaluate(()=>localStorage.getItem('studio-project-v1')?.includes('Character') ?? false), {timeout:15000}).toBe(true);
  await page.reload();
  await page.waitForFunction(()=>window.studioReady===true);
  expect(await page.evaluate(()=>Object.keys(JSON.parse(window.studio.inspect_scene()).objects).length)).toBe(8);
  expect(errors).toEqual([]);
});
