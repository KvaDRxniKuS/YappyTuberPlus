import {test,expect} from '@playwright/test';
test('list scrolling uses configurable motion and disabled preference commits immediately',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const result=await page.evaluate(async()=>{
  const {smoothScrollBy,cancelScrollMotion}=await import('/src/workspace/useScrollMotion.ts');const box=document.createElement('div');box.style.cssText='width:100px;height:100px;overflow:auto';const inner=document.createElement('div');inner.style.height='1000px';box.append(inner);document.body.append(box);
  document.documentElement.style.setProperty('--editor-motion-scroll-duration','300ms');smoothScrollBy(box,0,200);const initial=box.scrollTop;cancelScrollMotion(box);document.documentElement.dataset.editorMotion='off';smoothScrollBy(box,0,100);const disabled=box.scrollTop;box.remove();return {initial,disabled};
 });expect(result.initial).toBe(0);expect(result.disabled).toBe(100);
});

test('retargeted scrolling keeps moving and svg inside a horizontal block routes vertical wheel to parent',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const result=await page.evaluate(async()=>{
  const {smoothScrollBy}=await import('/src/workspace/useScrollMotion.ts');const parent=document.createElement('div');parent.style.cssText='width:180px;height:100px;overflow:auto;position:fixed;top:0;left:0;z-index:1000';parent.innerHTML='<div style="height:700px;width:400px"><div style="width:150px;overflow-x:auto"><svg width="300" height="40"><rect width="300" height="40"/></svg></div></div>';document.body.append(parent);document.documentElement.style.setProperty('--editor-motion-scroll-duration','600ms');await new Promise(r=>setTimeout(r,30));
  smoothScrollBy(parent,0,200);await new Promise(r=>setTimeout(r,220));const before=parent.scrollTop;smoothScrollBy(parent,0,150);await new Promise(r=>setTimeout(r,65));const after=parent.scrollTop;await new Promise(r=>setTimeout(r,700));const end=parent.scrollTop;
  const svg=parent.querySelector('rect')!;svg.dispatchEvent(new WheelEvent('wheel',{deltaY:70,bubbles:true,cancelable:true}));await new Promise(r=>setTimeout(r,700));const wheel=parent.scrollTop;parent.remove();return {before,after,end,wheel};
 });expect(result.after).toBeGreaterThan(result.before);expect(result.end).toBeCloseTo(350,0);expect(result.wheel).toBeGreaterThan(result.end);
});
