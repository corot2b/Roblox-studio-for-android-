import { test, expect } from '@playwright/test';

test('Rust WASM initializes, validates projects and renders at desktop and phone sizes', async ({page}) => {
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  await page.setViewportSize({width:1440,height:900});
  await page.goto('/');
  await page.waitForFunction(()=>window.studioReady===true);
  await expect(page.locator('#loading')).toBeHidden();
  const validation = await page.evaluate(async()=>{
    const mod=await import('/pkg/studio_editor.js');
    let rejected=false;
    try { mod.validate_project_json('{"format_version":999}'); } catch { rejected=true; }
    return rejected;
  });
  expect(validation).toBe(true);
  await page.screenshot({path:'test-results/studio-desktop.png'});
  for (const [width,height] of [[1024,768],[768,1024],[390,844],[844,390]]) {
    await page.setViewportSize({width,height});
    await page.screenshot({path:`test-results/studio-${width}.png`});
    expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true);
  }
  expect(errors).toEqual([]);
});
