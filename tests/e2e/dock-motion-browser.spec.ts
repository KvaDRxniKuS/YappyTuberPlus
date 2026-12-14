import {test,expect,type Page} from '@playwright/test';
async function setup(page:Page,animations=true){
 await page.addInitScript(enabled=>{
  localStorage.setItem('yappy.editor-preferences.v1',JSON.stringify({animations:enabled,animationMs:500,warnUnsaved:false}));
  (window as any).dockMotions=[];const animate=Element.prototype.animate;
  Element.prototype.animate=function(frames,options){const result=animate.call(this,frames,options);if(this.matches('[data-dock-tab]'))(window as any).dockMotions.push({id:(this as HTMLElement).dataset.dockTab,duration:result.effect?.getTiming().duration,frames:result.effect?.getKeyframes()});return result;};
 },animations);
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
}
async function reorder(page:Page){
 const transfer=await page.evaluateHandle(()=>new DataTransfer());
 await page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..').dispatchEvent('dragstart',{dataTransfer:transfer});
 const target=page.getByRole('tab',{name:/^Состояния/}),box=(await target.boundingBox())!;
 await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+2,clientY:box.y+box.height/2});
 await target.dispatchEvent('drop',{dataTransfer:transfer,clientX:box.x+2,clientY:box.y+box.height/2});
 await expect(page.locator('[data-dock-node="details"] [role="tab"]').nth(1)).toHaveText('Глобальные');
}
test('tab motion follows committed order and duration; preference change cancels all active presentation',async({page})=>{
 await setup(page);await reorder(page);
 const motions=await page.evaluate(()=>(window as any).dockMotions);expect(motions.length).toBeGreaterThan(0);expect(motions.every((m:any)=>m.duration===500)).toBe(true);
 expect(motions.some((m:any)=>m.frames[0].transform!=='translate(0px, 0px)')).toBe(true);
 await page.evaluate(()=>{document.documentElement.dataset.editorMotion='off';});
 await expect.poll(()=>page.locator('[data-dock-tab]').evaluateAll(elements=>elements.flatMap(el=>el.getAnimations()).length)).toBe(0);
 await expect(page.locator('[data-dock-node="details"] [role="tab"]').nth(1)).toHaveText('Глобальные');
});
test('disabled motion commits the same tab order without creating animations',async({page})=>{
 await setup(page,false);await reorder(page);expect(await page.evaluate(()=>(window as any).dockMotions)).toEqual([]);
});
