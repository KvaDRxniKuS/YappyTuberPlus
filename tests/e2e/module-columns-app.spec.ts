import {test,expect} from '@playwright/test';

test('app commits manual module columns to project, supports undo and restores on reload',async({page})=>{
 await page.goto('/');await expect(page.locator('.engine-status')).toHaveClass(/ready/,{timeout:15000});
 await page.getByRole('tab',{name:'Модули',exact:true}).click();
 const cards=page.locator('.modules-panel [data-module-card]');await expect(cards.first()).toBeVisible();
 const names=await cards.evaluateAll(items=>items.map(item=>item.getAttribute('data-module-name')));expect(names.length).toBeGreaterThanOrEqual(2);
 const first=names[0]!,second=names[1]!;
 const getCard=(name:string)=>page.locator('.modules-panel [data-module-name]').filter({has:page.locator(`[aria-label="Перетащить модуль ${name}"]`)});
 const source=getCard(second),target=getCard(first),box=await target.boundingBox();if(!box)throw Error('target not visible');
 await source.locator('.order-handle:visible').dragTo(target,{targetPosition:{x:box.width-3,y:10}});
 await expect(page.locator('.modules-panel [data-module-column]')).toHaveCount(2);
 const stored=()=>page.evaluate(()=>JSON.parse(localStorage.getItem('yappytuberplus.preset.v2')!));
 await expect.poll(async()=>{const p=await stored();return p.modules.find((m:any)=>m.name===second)?.layout?.column;}).toBe(1);
 const original=await stored();
 // Focusing the canvas routes undo to project history rather than an input.
 await page.locator('.scene-title').click();await page.keyboard.press('Control+z');
 await expect(page.locator('.modules-panel [data-module-column]')).toHaveCount(1);
 await page.keyboard.press('Control+Shift+z');await expect(page.locator('.modules-panel [data-module-column]')).toHaveCount(2);
 await expect.poll(async()=>{const p=await stored();return p.modules.find((m:any)=>m.name===second)?.layout?.column;}).toBe(1);
 await page.reload();await page.getByRole('tab',{name:'Модули',exact:true}).click();
 await expect(page.locator('.modules-panel [data-module-column]')).toHaveCount(2);
 const after=await stored();expect(after.modules.map((m:any)=>m.name)).toEqual(original.modules.map((m:any)=>m.name));
});
