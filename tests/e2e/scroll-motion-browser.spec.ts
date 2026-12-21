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
test('scroll reversal retargets within bounds and vertical edge chains to parent',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const result=await page.evaluate(async()=>{
  const {smoothScrollBy}=await import('/src/workspace/useScrollMotion.ts');const parent=document.createElement('div');parent.style.cssText='width:180px;height:100px;overflow:auto;position:fixed;top:0;left:0;z-index:1000';parent.innerHTML='<div style="height:700px"><div class="child" style="height:60px;overflow-y:auto"><div style="height:200px"></div></div></div>';document.body.append(parent);const child=parent.querySelector<HTMLElement>('.child')!;document.documentElement.style.setProperty('--editor-motion-scroll-duration','450ms');await new Promise(r=>setTimeout(r,40));
  smoothScrollBy(parent,0,200);await new Promise(r=>setTimeout(r,170));const before=parent.scrollTop;smoothScrollBy(parent,0,-120);await new Promise(r=>setTimeout(r,520));const reversed=parent.scrollTop;
  child.scrollTop=child.scrollHeight-child.clientHeight;child.firstElementChild!.dispatchEvent(new WheelEvent('wheel',{deltaY:80,bubbles:true,cancelable:true}));await new Promise(r=>setTimeout(r,520));const after=parent.scrollTop,childAfter=child.scrollTop;parent.remove();return {before,reversed,after,childAfter};
 });expect(result.before).toBeGreaterThan(0);expect(result.reversed).toBeCloseTo(80,0);expect(result.after).toBeCloseTo(160,0);expect(result.childAfter).toBe(140);
});

test('wheel over text inputs and textareas animates the appropriate nested scroller',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const result=await page.evaluate(async()=>{
  const parent=document.createElement('div');parent.style.cssText='width:200px;height:100px;overflow:auto;position:fixed;z-index:1000';parent.innerHTML='<div style="height:700px"><input type="text" value="hello"><textarea style="display:block;height:40px;overflow:auto">'+Array(30).fill('line').join('\n')+'</textarea><input type="number" value="5"></div>';document.body.append(parent);
  document.documentElement.style.setProperty('--editor-motion-scroll-duration','350ms');await new Promise(r=>setTimeout(r,40));
  const input=parent.querySelector('input')!,text=parent.querySelector('textarea')!,number=parent.querySelector('input[type=number]')!;
  input.dispatchEvent(new WheelEvent('wheel',{deltaY:100,bubbles:true,cancelable:true}));const initial=parent.scrollTop;await new Promise(r=>setTimeout(r,450));const parentAfter=parent.scrollTop;
  text.dispatchEvent(new WheelEvent('wheel',{deltaY:80,bubbles:true,cancelable:true}));const childInitial=text.scrollTop;await new Promise(r=>setTimeout(r,450));const childAfter=text.scrollTop,parentStill=parent.scrollTop;
  text.scrollTop=text.scrollHeight-text.clientHeight;text.dispatchEvent(new WheelEvent('wheel',{deltaY:60,bubbles:true,cancelable:true}));await new Promise(r=>setTimeout(r,450));const chained=parent.scrollTop;
  number.focus();const event=new WheelEvent('wheel',{deltaY:80,bubbles:true,cancelable:true});number.dispatchEvent(event);parent.remove();return {initial,parentAfter,childInitial,childAfter,parentStill,chained,numberPrevented:event.defaultPrevented};
 });expect(result.initial).toBe(0);expect(result.parentAfter).toBe(100);expect(result.childInitial).toBe(0);expect(result.childAfter).toBe(80);expect(result.parentStill).toBe(100);expect(result.chained).toBe(160);expect(result.numberPrevented).toBe(false);
});

test('wheel over the real script editor animates its CodeMirror scroller',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('tab',{name:/Скрипт объекта/}).click();
 const content=page.locator('.cm-content:visible');await content.click();await page.keyboard.press('Control+End');await page.keyboard.insertText('\n'+Array(100).fill('// scrolling').join('\n'));
 const scroller=page.locator('.cm-scroller:visible');await scroller.evaluate(el=>{el.scrollTop=0;document.documentElement.style.setProperty('--editor-motion-scroll-duration','400ms');});await page.waitForTimeout(60);
 const result=await content.evaluate(async(el)=>{const scroller=el.closest<HTMLElement>('.cm-scroller')!;const event=new WheelEvent('wheel',{deltaY:140,bubbles:true,cancelable:true});el.dispatchEvent(event);const initial=scroller.scrollTop;await new Promise(r=>setTimeout(r,520));return {initial,end:scroller.scrollTop,prevented:event.defaultPrevented};});
 expect(result.prevented).toBe(true);expect(result.initial).toBe(0);expect(result.end).toBeGreaterThan(0);
});

test('wheel over an unfocused VTube Studio port field animates its module panel',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('tab',{name:'Модули',exact:true}).click();await page.getByRole('button',{name:'Добавить модуль'}).click();
 await page.getByPlaceholder('Поиск по библиотеке шаблонов').fill('VTube Studio');await page.locator('.module-palette-item').filter({hasText:'VTube Studio'}).click();
 // The tracker deliberately shows a narrow-space warning below its declared
 // minimum; provide enough width for this scroll-specific test.
 await page.locator('.modules-panel').evaluate(el=>{(el as HTMLElement).style.width='700px';});
 const field=page.getByTitle('Порт приложения на телефоне',{exact:true});await expect(field).toBeVisible();
 const result=await field.evaluate(async(el)=>{const parent=el.closest<HTMLElement>('.modules-panel')!;parent.scrollTop=0;document.documentElement.style.setProperty('--editor-motion-scroll-duration','400ms');await new Promise(r=>setTimeout(r,80));(document.activeElement as HTMLElement)?.blur();const wheel=new WheelEvent('wheel',{deltaY:100,bubbles:true,cancelable:true});el.dispatchEvent(wheel);const initial=parent.scrollTop;await new Promise(r=>setTimeout(r,520));return {initial,end:parent.scrollTop,prevented:wheel.defaultPrevented};});
 expect(result.prevented).toBe(true);expect(result.initial).toBe(0);expect(result.end).toBeGreaterThan(0);
});
