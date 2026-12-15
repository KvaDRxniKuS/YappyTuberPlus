import {test,expect} from '@playwright/test';
test('list scrolling uses configurable motion and disabled preference commits immediately',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const result=await page.evaluate(async()=>{
  const {smoothScrollBy,cancelScrollMotion}=await import('/src/workspace/useScrollMotion.ts');const box=document.createElement('div');box.style.cssText='width:100px;height:100px;overflow:auto';const inner=document.createElement('div');inner.style.height='1000px';box.append(inner);document.body.append(box);
  document.documentElement.style.setProperty('--editor-motion-scroll-duration','300ms');smoothScrollBy(box,0,200);const initial=box.scrollTop;cancelScrollMotion(box);document.documentElement.dataset.editorMotion='off';smoothScrollBy(box,0,100);const disabled=box.scrollTop;box.remove();return {initial,disabled};
 });expect(result.initial).toBe(0);expect(result.disabled).toBe(100);
});
