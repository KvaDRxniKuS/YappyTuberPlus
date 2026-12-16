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
 const motions=await page.evaluate(()=>(window as any).dockMotions);expect(motions.length).toBeGreaterThan(0);expect(motions.some((m:any)=>m.id==='globals')).toBe(true);expect(motions.every((m:any)=>m.duration===500)).toBe(true);
 expect(motions.some((m:any)=>m.frames[0].transform!=='translate(0px, 0px)')).toBe(true);
 await page.evaluate(()=>{document.documentElement.dataset.editorMotion='off';});
 await expect.poll(()=>page.locator('[data-dock-tab]').evaluateAll(elements=>elements.flatMap(el=>el.getAnimations()).length)).toBe(0);
 await expect(page.locator('[data-dock-node="details"] [role="tab"]').nth(1)).toHaveText('Глобальные');
});
test('disabled motion commits the same tab order without creating animations',async({page})=>{
 await setup(page,false);await reorder(page);expect(await page.evaluate(()=>(window as any).dockMotions)).toEqual([]);
});

test('detached hosts follow owner motion changes without taking over preference writes',async({page,context})=>{
 await context.addInitScript(()=>document.addEventListener('DOMContentLoaded',()=>{
  if(new URLSearchParams(location.search).has('linkedPanel'))document.documentElement.dataset.linkedMountedAtReady=String(!!document.querySelector('.linked-panel-window'));
 }));
 // Two editor boots plus native-popup emulation and a reload exceed the single-page
 // 35 s budget on software-rendered CI; readiness assertions remain unchanged.
 test.setTimeout(60000);
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 await page.getByRole('tab',{name:/Скрипт объекта/}).click();const popup=page.waitForEvent('popup');await page.getByRole('tab',{name:/Скрипт объекта/}).click({button:'right'});await page.getByRole('button',{name:'Отделить: Скрипт объекта',exact:true}).click();const child=await popup;
 await expect(child.locator('.cm-content')).toBeVisible();await page.bringToFront();await page.getByRole('button',{name:'Параметры',exact:true}).click();
 const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();
 await dialog.getByLabel('Анимации редактора',{exact:true}).uncheck();await expect(child.locator('html')).toHaveAttribute('data-editor-motion','off');
 await dialog.getByLabel('Анимации редактора',{exact:true}).check();await dialog.getByLabel('Длительность: Перестановка вкладок',{exact:true}).fill('300');
 await expect(child.locator('html')).toHaveAttribute('data-editor-motion','on');await expect.poll(()=>child.locator('html').evaluate(el=>(el as HTMLElement).style.getPropertyValue('--editor-motion-tabMove-duration'))).toBe('300ms');
 await child.bringToFront();await child.reload({waitUntil:'domcontentloaded'});await expect(child.locator('html')).toHaveAttribute('data-linked-mounted-at-ready','true');await expect(child.locator('.cm-content')).toBeVisible();await expect.poll(()=>child.locator('html').evaluate(el=>(el as HTMLElement).style.getPropertyValue('--editor-motion-tabMove-duration'))).toBe('300ms');
});

test('active capsule covers close button and targets active tab layout after reorder',async({page})=>{
 await setup(page);await page.getByRole('tab',{name:'Глобальные',exact:true}).click();await reorder(page);
 const header=page.locator('[data-dock-node="details"] .dock-tabs');
 await expect.poll(()=>header.evaluate(el=>{const shape=el.querySelector<HTMLElement>('.dock-active-shape')!,tab=el.querySelector<HTMLElement>('[role=tab][aria-selected=true]')!.closest<HTMLElement>('[data-dock-tab]')!;return [shape.style.left,shape.style.top,shape.style.width,shape.style.height].join(',')===[`${tab.offsetLeft}px`,`${tab.offsetTop}px`,`${tab.offsetWidth}px`,`${tab.offsetHeight}px`].join(',');})).toBe(true);
});

test('enabling motion does not replay the entrance of already open settings',async({page})=>{
 await setup(page,false);await page.getByRole('button',{name:'Параметры',exact:true}).click();
 const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();
 await dialog.getByLabel('Анимации редактора',{exact:true}).check();await expect(dialog).toHaveClass(/motion-no-enter/);
 expect(await dialog.evaluate(el=>el.getAnimations().filter(a=>a instanceof CSSAnimation).length)).toBe(0);
});

test('closing dialog removes live controls immediately and animates inert snapshot; reopen clears it',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Параметры',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await expect(dialog).toBeVisible();
 await dialog.getByRole('button',{name:'Закрыть параметры'}).click();await expect(dialog).toHaveCount(0);const exit=page.locator('[data-exit-snapshot=true]');await expect(exit).toHaveAttribute('aria-hidden','true');await expect(exit).toHaveAttribute('inert','');
 await page.getByRole('button',{name:'Параметры',exact:true}).click();await expect(page.getByRole('dialog',{name:'Параметры приложения'})).toBeVisible();await expect(exit).toHaveCount(0);
});

test('settings tab switch animates outgoing inert content and incoming live content',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Параметры',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Параметры приложения'});
 await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();const outgoing=dialog.locator('.editor-settings-content[aria-hidden=true]');await expect(outgoing).toHaveCount(1);await expect(outgoing).toHaveAttribute('inert','');
 const live=dialog.getByRole('tabpanel');expect(await live.evaluate(el=>el.getAnimations().length)).toBeGreaterThan(0);expect(await outgoing.evaluate(el=>el.getAnimations().length)).toBeGreaterThan(0);
 expect(await dialog.evaluate(el=>el.getAnimations().some(animation=>(animation.effect as KeyframeEffect).getKeyframes().some(frame=>frame.height!==undefined)))).toBe(true);
 await expect(outgoing).toHaveCount(0);await expect(dialog.getByLabel('Анимации редактора')).toBeVisible();
});

test('dock content slides both ways without duplicating live panels',async({page})=>{
 await setup(page);const leaf=page.locator('[data-dock-node="details"]');await leaf.getByRole('tab',{name:/^Состояния/}).click();
 const clone=leaf.locator('.dock-slot[aria-hidden=true]');await expect(clone).toHaveCount(1);await expect(clone).toHaveAttribute('inert','');expect(await clone.evaluate(el=>el.getAnimations().length)).toBeGreaterThan(0);await expect(clone).toHaveCount(0);
 await expect(leaf.locator('.dock-slot:not([aria-hidden=true]) .dock-panel-content')).toHaveCount(1);
});

test('dragged tab starts settling from its original position',async({page})=>{
 await setup(page);const tab=page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..'),target=page.getByRole('tab',{name:/^Состояния/});const start=(await tab.boundingBox())!,destination=(await target.boundingBox())!,x=destination.x+2,y=destination.y+destination.height/2;
 const transfer=await page.evaluateHandle(()=>new DataTransfer());await tab.dispatchEvent('dragstart',{dataTransfer:transfer,clientX:start.x+10,clientY:start.y+10});await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:x,clientY:y});await target.dispatchEvent('drop',{dataTransfer:transfer,clientX:x,clientY:y});
 await expect.poll(()=>page.evaluate(()=>(window as any).dockMotions.some((m:any)=>m.id==='globals'))).toBe(true);
 const data=await tab.evaluate((el,drop)=>{const frame=(window as any).dockMotions.find((m:any)=>m.id==='globals').frames[0];const startTransform=new DOMMatrixReadOnly(frame.transform);const current=new DOMMatrixReadOnly(getComputedStyle(el).transform);return {startX:startTransform.m41,finalX:el.getBoundingClientRect().left-current.m41,drop};},{x,y});
 expect(Math.abs(data.finalX+data.startX-start.x)).toBeLessThan(2);
});

test('swipe preference uses opaque full-distance vertical and horizontal transitions',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Параметры',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();
 const mode=dialog.getByLabel('Режим переключения вкладок');await expect(mode).toHaveValue('fading');await mode.selectOption('swipe');await expect(page.locator('html')).toHaveAttribute('data-tab-transition','swipe');
 await dialog.getByRole('tab',{name:'Автосохранение',exact:true}).click();const live=dialog.getByRole('tabpanel');
 const vertical=await live.evaluate(el=>({height:el.getBoundingClientRect().height,overflow:(el.parentElement as HTMLElement).style.overflow,frames:(el.getAnimations()[0]?.effect as KeyframeEffect)?.getKeyframes()}));
 expect(vertical.overflow).toBe('hidden');expect(vertical.frames[0].opacity).toBeUndefined();expect(vertical.frames[1].opacity).toBeUndefined();expect(vertical.frames[0].transform).toContain('translateY');expect(Math.abs(parseFloat(vertical.frames[0].transform!.match(/[-\d.]+/)![0]))).toBeCloseTo(vertical.height,0);
 await dialog.getByRole('button',{name:'Закрыть параметры'}).click();const leaf=page.locator('[data-dock-node="details"]');await leaf.getByRole('tab',{name:/^Состояния/}).click();
 const horizontal=await leaf.locator('.dock-slot:not([aria-hidden=true])').evaluate(el=>({width:el.getBoundingClientRect().width,frames:(el.getAnimations()[0]?.effect as KeyframeEffect)?.getKeyframes()}));expect(horizontal.frames[0].opacity).toBeUndefined();expect(horizontal.frames[0].transform).toContain('translateX');expect(Math.abs(parseFloat(horizontal.frames[0].transform!.match(/[-\d.]+/)![0]))).toBeCloseTo(horizontal.width,0);
 await expect(leaf.locator('.dock-slot[aria-hidden=true]')).toHaveCount(0);await expect(leaf.locator('.dock-slot:not([aria-hidden=true]) .dock-panel-content')).toHaveCount(1);
});

test('rapid reversal resumes incoming and outgoing tabs from their displayed positions',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Параметры',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();
 const before=await dialog.evaluate(el=>{const live=el.querySelector<HTMLElement>('.editor-settings-content:not([aria-hidden])')!,copy=el.querySelector<HTMLElement>('.editor-settings-content[aria-hidden]')!;for(const item of [live,copy])for(const a of item.getAnimations()){a.pause();a.currentTime=200;}return {live:getComputedStyle(live).transform,copy:getComputedStyle(copy).transform,liveOpacity:getComputedStyle(live).opacity,copyOpacity:getComputedStyle(copy).opacity};});
 await dialog.getByRole('tab',{name:'Автосохранение',exact:true}).dispatchEvent('click');
 const after=await dialog.evaluate(el=>{const live=el.querySelector<HTMLElement>('.editor-settings-content:not([aria-hidden])')!,copy=el.querySelector<HTMLElement>('.editor-settings-content[aria-hidden]')!;return {live:(live.getAnimations()[0].effect as KeyframeEffect).getKeyframes()[0],copy:(copy.getAnimations()[0].effect as KeyframeEffect).getKeyframes()[0]};});
 expect(after.live.transform).toBe(before.copy);expect(after.copy.transform).toBe(before.live);expect(Number(after.live.opacity)).toBeCloseTo(Number(before.copyOpacity),4);expect(Number(after.copy.opacity)).toBeCloseTo(Number(before.liveOpacity),4);
});

test('swipe reversal resumes from the visible opaque positions',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Параметры',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();await dialog.getByLabel('Режим переключения вкладок').selectOption('swipe');await dialog.getByRole('tab',{name:'Автосохранение',exact:true}).click();
 const before=await dialog.evaluate(el=>{const live=el.querySelector<HTMLElement>('.editor-settings-content:not([aria-hidden])')!,copy=el.querySelector<HTMLElement>('.editor-settings-content[aria-hidden]')!;for(const item of [live,copy])for(const a of item.getAnimations()){a.pause();a.currentTime=200;}return {live:getComputedStyle(live).transform,copy:getComputedStyle(copy).transform};});
 await dialog.getByRole('tab',{name:'Анимации',exact:true}).dispatchEvent('click');const after=await dialog.evaluate(el=>{const live=el.querySelector<HTMLElement>('.editor-settings-content:not([aria-hidden])')!,copy=el.querySelector<HTMLElement>('.editor-settings-content[aria-hidden]')!;return {live:(live.getAnimations()[0].effect as KeyframeEffect).getKeyframes()[0],copy:(copy.getAnimations()[0].effect as KeyframeEffect).getKeyframes()[0]};});
 expect(after.live.transform).toBe(before.copy);expect(after.copy.transform).toBe(before.live);expect(after.live.opacity).toBeUndefined();expect(after.copy.opacity).toBeUndefined();
});

test('motion settings use separate readable blocks at ordinary and narrow widths',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Параметры',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();const rows=dialog.locator('.editor-motion-row');await expect(rows).toHaveCount(7);
 const fits=()=>rows.evaluateAll(items=>items.every(row=>[...row.querySelectorAll('input,select')].every(input=>{const r=row.getBoundingClientRect(),c=input.getBoundingClientRect();return c.left>=r.left-1&&c.right<=r.right+1;})));
 expect(await fits()).toBe(true);await page.setViewportSize({width:500,height:800});await expect.poll(fits).toBe(true);await expect(dialog.getByLabel('Длительность: Переключение вкладок')).toBeVisible();
});

test('group detach button follows the animated tab layout after closing a tab',async({page})=>{
 await setup(page);const header=page.locator('[data-dock-node="details"] .dock-tabs'),button=header.getByRole('button',{name:'Отделить группу'}),close=header.getByRole('button',{name:'Скрыть: Глобальные',exact:true});await close.scrollIntoViewIfNeeded();const before=(await button.boundingBox())!,beforeScroll=await header.evaluate(el=>el.scrollLeft);
 await close.click();const result=await button.evaluate(el=>{const a=el.getAnimations().find(x=>(x.effect as KeyframeEffect).getKeyframes().some(f=>f.transform));const frames=(a?.effect as KeyframeEffect)?.getKeyframes();return {frames,rect:el.getBoundingClientRect().left,current:new DOMMatrixReadOnly(getComputedStyle(el).transform).m41,delta:frames?new DOMMatrixReadOnly(frames[0].transform!).m41:0};});
 expect(result.frames).toBeTruthy();const afterScroll=await header.evaluate(el=>el.scrollLeft);expect(Math.abs(result.rect-result.current+result.delta-(before.x-(afterScroll-beforeScroll)))).toBeLessThan(2);
});

test('tab moved between groups morphs from its old location in an inert unclipped snapshot',async({page})=>{
 await setup(page);const tab=page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..'),target=page.getByRole('tab',{name:'Сцена',exact:true}),start=(await tab.boundingBox())!,box=(await target.boundingBox())!,transfer=await page.evaluateHandle(()=>new DataTransfer());
 await tab.dispatchEvent('dragstart',{dataTransfer:transfer,clientX:start.x+10,clientY:start.y+10});await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+2,clientY:box.y+box.height/2});await target.dispatchEvent('drop',{dataTransfer:transfer,clientX:box.x+2,clientY:box.y+box.height/2});
 const flight=page.locator('[data-dock-flight=true]');await expect(flight).toHaveCount(1);await expect(flight).toHaveAttribute('inert','');const result=await flight.evaluate(el=>{const a=el.getAnimations()[0],f=(a.effect as KeyframeEffect).getKeyframes()[0],transform=new DOMMatrixReadOnly(f.transform!),style=getComputedStyle(el);return {x:parseFloat(style.left)+transform.m41,y:parseFloat(style.top)+transform.m42};});expect(Math.abs(result.x-start.x)).toBeLessThan(2);expect(Math.abs(result.y-start.y)).toBeLessThan(2);
 const mid=await flight.evaluate(el=>{const a=el.getAnimations()[0];a.pause();a.currentTime=250;const r=el.getBoundingClientRect(),style=getComputedStyle(el);return {x:r.left,y:r.top,visibility:style.visibility};});expect(mid.visibility).toBe('visible');expect(Math.hypot(mid.x-start.x,mid.y-start.y)).toBeGreaterThan(1);await expect(page.locator('[data-dock-tab="globals"]:not([data-dock-flight])')).toHaveCSS('visibility','hidden');await flight.evaluate(el=>el.getAnimations()[0].play());await expect(flight).toHaveCount(0);await expect(page.getByRole('tab',{name:'Глобальные',exact:true})).toBeVisible();
});
test('interrupted cross-group tab movement continues from the visible snapshot',async({page})=>{
 await setup(page);const tab=page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..'),target=page.getByRole('tab',{name:'Сцена',exact:true}),start=(await tab.boundingBox())!,box=(await target.boundingBox())!,transfer=await page.evaluateHandle(()=>new DataTransfer());await tab.dispatchEvent('dragstart',{dataTransfer:transfer,clientX:start.x+10,clientY:start.y+10});await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+2,clientY:box.y+box.height/2});await target.dispatchEvent('drop',{dataTransfer:transfer,clientX:box.x+2,clientY:box.y+box.height/2});
 const flight=page.locator('[data-dock-flight=true]');await expect(flight).toHaveCount(1);const before=await flight.evaluate(el=>{const animation=el.getAnimations()[0];animation.pause();animation.currentTime=200;const r=el.getBoundingClientRect();return {x:r.left,y:r.top};});await page.getByRole('button',{name:'Скрыть: Состояния',exact:true}).dispatchEvent('click');await expect(flight).toHaveCount(1);const after=await flight.evaluate(el=>{const a=el.getAnimations()[0],f=(a.effect as KeyframeEffect).getKeyframes()[0],m=new DOMMatrixReadOnly(f.transform!),s=getComputedStyle(el);return {x:parseFloat(s.left)+m.m41,y:parseFloat(s.top)+m.m42};});expect(Math.abs(after.x-before.x)).toBeLessThan(2);expect(Math.abs(after.y-before.y)).toBeLessThan(2);await expect(flight).toHaveCount(0);await expect(page.getByRole('tab',{name:'Глобальные',exact:true})).toBeVisible();
});
test('settings dialog morphs when content grows on the same page',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Параметры',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await expect(dialog).toBeVisible();await page.waitForTimeout(150);
 await dialog.locator('.editor-settings-fields').evaluate(el=>{const block=document.createElement('div');block.style.height='180px';block.textContent='additional content';el.appendChild(block);});
 await expect.poll(()=>dialog.evaluate(el=>el.getAnimations().some(a=>(a.effect as KeyframeEffect).getKeyframes().some(f=>f.height!==undefined)))).toBe(true);await expect(dialog.getByRole('tab',{name:'Автосохранение'})).toBeVisible();
});

test('horizontal tab transitions keep incoming and outgoing content aligned vertically',async({page})=>{
 await setup(page);const leaf=page.locator('[data-dock-node="details"]');
 for(const mode of ['fading','swipe']){
  await page.evaluate(mode=>{document.documentElement.dataset.tabTransition=mode;document.documentElement.style.setProperty('--editor-motion-tabSwitch-duration','1200ms');},mode);await page.waitForTimeout(50);
  const live=leaf.locator('.dock-slot:not([aria-hidden=true])'),before=(await live.boundingBox())!;
  const tab=mode==='fading'?leaf.getByRole('tab',{name:/^Состояния/}):leaf.getByRole('tab',{name:'Глобальные',exact:true});await tab.click();
  const values=await leaf.evaluate(el=>{const live=el.querySelector<HTMLElement>('.dock-slot:not([aria-hidden])')!,copy=el.querySelector<HTMLElement>('.dock-slot[aria-hidden]')!;for(const item of [live,copy])for(const a of item.getAnimations()){a.pause();a.currentTime=450;}return {live:live.getBoundingClientRect().top,copy:copy.getBoundingClientRect().top};});
  expect(Math.abs(values.live-before.y)).toBeLessThan(.5);expect(Math.abs(values.copy-before.y)).toBeLessThan(.5);
  await page.evaluate(()=>{document.documentElement.dataset.editorMotion='off';});await page.waitForTimeout(40);await page.evaluate(()=>{document.documentElement.dataset.editorMotion='on';});
 }
});

test('drag captures the current tab position after layout changes',async({page})=>{
 await setup(page);const tab=page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..'),target=page.getByRole('tab',{name:/^Состояния/});
 await tab.evaluate(el=>{(el as HTMLElement).style.marginLeft='36px';});const start=(await tab.boundingBox())!,destination=(await target.boundingBox())!,transfer=await page.evaluateHandle(()=>new DataTransfer());
 await tab.dispatchEvent('dragstart',{dataTransfer:transfer,clientX:start.x+10,clientY:start.y+10});await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:destination.x+2,clientY:destination.y+destination.height/2});await target.dispatchEvent('drop',{dataTransfer:transfer,clientX:destination.x+2,clientY:destination.y+destination.height/2});
 await expect.poll(()=>page.evaluate(()=>(window as any).dockMotions.some((m:any)=>m.id==='globals'))).toBe(true);
 const x=await tab.evaluate(el=>{const frame=(window as any).dockMotions.find((m:any)=>m.id==='globals').frames[0],m=new DOMMatrixReadOnly(frame.transform),current=new DOMMatrixReadOnly(getComputedStyle(el).transform);return el.getBoundingClientRect().left-current.m41+m.m41;});expect(Math.abs(x-start.x)).toBeLessThan(2);
});

test('tab and group drags use a transparent drag image rather than a cursor ghost',async({page})=>{
 await setup(page);const target=page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..');
 const transfer=await page.evaluateHandle(()=>{const data=new DataTransfer();(window as any).dragImages=[];data.setDragImage=(el,x,y)=>{(window as any).dragImages.push({tag:el.tagName,width:(el as HTMLCanvasElement).width,height:(el as HTMLCanvasElement).height,x,y});};return data;});
 await target.dispatchEvent('dragstart',{dataTransfer:transfer});await target.dispatchEvent('dragend',{dataTransfer:transfer});await page.locator('[data-dock-node="details"] .dock-tabs').dispatchEvent('dragstart',{dataTransfer:transfer});
 const images=await page.evaluate(()=>(window as any).dragImages);expect(images).toEqual([{tag:'CANVAS',width:1,height:1,x:0,y:0},{tag:'CANVAS',width:1,height:1,x:0,y:0}]);
});

test('settings controls use application styling and allow selecting explanatory text',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Параметры',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Параметры приложения'});
 const note=dialog.getByText(/Запись в файл начинается/),select=dialog.getByLabel('Интервал автосохранения');
 const styles=await note.evaluate(el=>({selectable:getComputedStyle(el).userSelect,selection:getComputedStyle(el,'::selection').backgroundColor}));expect(styles.selectable).toBe('text');expect(styles.selection).not.toBe('rgba(0, 0, 0, 0)');
 const control=await select.evaluate(el=>({background:getComputedStyle(el).backgroundColor,border:getComputedStyle(el).borderTopStyle,radius:parseFloat(getComputedStyle(el).borderRadius)}));expect(control.background).not.toBe('rgba(0, 0, 0, 0)');expect(control.border).toBe('solid');expect(control.radius).toBeGreaterThan(0);
 await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();await dialog.getByLabel('Режим переключения вкладок').selectOption('swipe');await expect(dialog.getByLabel('Режим переключения вкладок')).toHaveValue('swipe');
});

test('native pointer drag visibly moves the dropped tab from its original position',async({page})=>{
 await setup(page);await page.evaluate(()=>document.documentElement.style.setProperty('--editor-motion-tabMove-duration','1200ms'));await page.waitForTimeout(100);
 const tab=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.getByRole('tab',{name:/^Поведение/}),a=(await tab.boundingBox())!,b=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+4,b.y+b.height/2,{steps:12});await page.mouse.up();
 await expect.poll(()=>page.evaluate(()=>(window as any).dockMotions.some((m:any)=>m.id==='states'))).toBe(true);
 const result=await tab.evaluate(async el=>{const a=el.getAnimations().find(a=>a.playState==='running');if(!a)return null;const r=el.getBoundingClientRect();await new Promise(resolve=>setTimeout(resolve,350));const next=el.getBoundingClientRect();return {start:r.left,mid:next.left,alive:a.playState};});
 expect(result).not.toBeNull();expect(Math.abs(result!.start-a.x)).toBeLessThan(20);expect(Math.abs(result!.mid-result!.start)).toBeGreaterThan(3);expect(result!.alive).toBe('running');
});

test('native pointer cross-group drop keeps a visible moving tab until arrival',async({page})=>{
 await setup(page);await page.evaluate(()=>document.documentElement.style.setProperty('--editor-motion-tabMove-duration','1200ms'));await page.waitForTimeout(100);
 const source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.getByRole('tab',{name:'Сцена',exact:true}),a=(await source.boundingBox())!,b=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+4,b.y+b.height/2,{steps:15});await page.mouse.up();
 const flight=page.locator('[data-dock-flight=true]');await expect(flight).toHaveCount(1);const result=await flight.evaluate(async el=>{const a=el.getAnimations()[0];if(!a)return null;const r=el.getBoundingClientRect();await new Promise(resolve=>setTimeout(resolve,350));const next=el.getBoundingClientRect();return {start:{x:r.x,y:r.y},mid:{x:next.x,y:next.y},state:a.playState,visible:getComputedStyle(el).visibility};});
 expect(result).not.toBeNull();expect(Math.hypot(result!.start.x-a.x,result!.start.y-a.y)).toBeLessThan(30);expect(Math.hypot(result!.mid.x-result!.start.x,result!.mid.y-result!.start.y)).toBeGreaterThan(5);expect(result!.state).toBe('running');expect(result!.visible).toBe('visible');
});

test('native pointer drop from a disappearing group keeps the flight aligned with the moving destination',async({page})=>{
 await setup(page);await page.evaluate(()=>{document.documentElement.style.setProperty('--editor-motion-tabMove-duration','1200ms');document.documentElement.style.setProperty('--editor-motion-panelMove-duration','1200ms');});await page.waitForTimeout(100);
 const source=page.getByRole('tab',{name:'Сцена',exact:true}).locator('..'),target=page.getByRole('tab',{name:/^Состояния/}),a=(await source.boundingBox())!,b=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+4,b.y+b.height/2,{steps:15});await page.mouse.up();
 const flight=page.locator('[data-dock-flight=true][data-dock-tab=scene]');await expect(flight).toHaveCount(1);const result=await flight.evaluate(el=>{const a=el.getAnimations()[0];a.pause();a.currentTime=0;const start=el.getBoundingClientRect();a.currentTime=1190;const end=el.getBoundingClientRect();return {start:{x:start.x,y:start.y},end:{x:end.x,y:end.y}};});
 expect(Math.hypot(result.start.x-a.x,result.start.y-a.y)).toBeLessThan(3);
 const live=page.locator('[data-dock-tab="scene"]:not([data-dock-flight])');await page.waitForTimeout(1250);const destination=(await live.boundingBox())!;expect(Math.hypot(result.end.x-destination.x,result.end.y-destination.y)).toBeLessThan(4);
});

test('moving a group into a new split animates even when leaf order stays the same',async({page})=>{
 await setup(page);await page.evaluate(()=>{document.documentElement.style.setProperty('--editor-motion-tabMove-duration','1200ms');document.documentElement.style.setProperty('--editor-motion-panelMove-duration','1200ms');});await page.waitForTimeout(100);
 const before=(await page.getByRole('tab',{name:'Сцена',exact:true}).boundingBox())!,arrowBefore=(await page.locator('[data-dock-action=view]').boundingBox())!;const source=page.locator('[data-dock-node="tree"] .dock-tabs'),details=page.locator('[data-dock-node="view"]'),a=(await source.boundingBox())!,b=(await details.boundingBox())!;
 await page.mouse.move(a.x+a.width-40,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+b.width/2,b.y+Math.min(65,b.height*.2),{steps:16});
 await expect(page.locator('.dock-drop-region.zone-active[data-dock-edge="top"]')).toBeVisible();await page.mouse.up();
 const tab=page.locator('[data-dock-flight=true][data-dock-tab=scene]');await expect(tab).toHaveCount(1);
 const start=await tab.evaluate(el=>{for(const animation of el.getAnimations()){animation.pause();animation.currentTime=0;}const r=el.getBoundingClientRect();return {x:r.x,y:r.y};});expect(Math.hypot(start.x-before.x,start.y-before.y)).toBeLessThan(3);
 const arrow=page.locator('[data-dock-flight=true][data-dock-action=view]');await expect(arrow).toHaveCount(1);const initial=await arrow.evaluate(el=>{const animation=el.getAnimations()[0];animation.pause();animation.currentTime=0;const r=el.getBoundingClientRect();return {x:r.x,y:r.y};});expect(Math.hypot(initial.x-arrowBefore.x,initial.y-arrowBefore.y)).toBeLessThan(3);
});

test('dragging a tab into a panel split visibly morphs it from its original location',async({page})=>{
 await setup(page);await page.evaluate(()=>{document.documentElement.style.setProperty('--editor-motion-tabMove-duration','1600ms');document.documentElement.style.setProperty('--editor-motion-panelMove-duration','1600ms');});await page.waitForTimeout(60);
 const source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),sourceGroup=(await source.locator('xpath=ancestor::*[contains(@class,"dock-leaf")]').boundingBox())!,target=page.locator('[data-dock-node="view"]'),a=(await source.boundingBox())!,b=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+Math.max(50,b.width*.2),b.y+b.height*.55,{steps:15});await expect(page.locator('.dock-drop-region.zone-active[data-dock-edge=left]')).toBeVisible();await page.mouse.up();
 const flight=page.locator('[data-dock-flight=true][data-dock-tab=states]');await expect(flight).toHaveCount(1);
 const result=await flight.evaluate(el=>{const a=el.getAnimations()[0];a.pause();a.currentTime=0;const first=el.getBoundingClientRect();a.currentTime=800;const mid=el.getBoundingClientRect();a.currentTime=1599;const last=el.getBoundingClientRect();return {first:{x:first.x,y:first.y},mid:{x:mid.x,y:mid.y},last:{x:last.x,y:last.y},visible:getComputedStyle(el).visibility};});
 expect(Math.hypot(result.first.x-a.x,result.first.y-a.y)).toBeLessThan(4);expect(Math.hypot(result.mid.x-result.first.x,result.mid.y-result.first.y)).toBeGreaterThan(20);expect(Math.hypot(result.last.x-result.mid.x,result.last.y-result.mid.y)).toBeGreaterThan(20);expect(result.visible).toBe('visible');
 const leaf=page.locator('[data-dock-tab=states]:not([data-dock-flight])').locator('xpath=ancestor::*[contains(@class,"dock-leaf")]');
 const panel=await leaf.evaluate(el=>{const anim=el.getAnimations().find(a=>(a.effect as KeyframeEffect).getKeyframes().some(f=>f.width));if(!anim)return null;anim.pause();anim.currentTime=0;const first=el.getBoundingClientRect();const node=el as HTMLElement,previous=node.style.pointerEvents;node.style.pointerEvents='auto';const hit=document.elementFromPoint(first.x+first.width/2,first.y+first.height/2);const unclipped=!!hit&&el.contains(hit);node.style.pointerEvents=previous;anim.currentTime=800;const mid=el.getBoundingClientRect();return {first:{x:first.x,y:first.y,width:first.width,height:first.height},mid:{x:mid.x,y:mid.y,width:mid.width,height:mid.height},unclipped};});
 expect(panel).not.toBeNull();expect(panel!.unclipped).toBe(true);expect(Math.hypot(panel!.first.x-sourceGroup.x,panel!.first.y-sourceGroup.y)).toBeLessThan(4);expect(panel!.first.width).toBeCloseTo(sourceGroup.width,0);expect(panel!.first.height).toBeCloseTo(sourceGroup.height,0);expect(Math.hypot(panel!.mid.x-panel!.first.x,panel!.mid.y-panel!.first.y)).toBeGreaterThan(10);
 await leaf.evaluate(el=>el.getAnimations().forEach(a=>a.play()));await flight.evaluate(el=>el.getAnimations().forEach(a=>a.play()));await expect(leaf).toHaveCSS('position','relative');await expect(leaf.locator('.dock-panel-content')).toHaveCount(1);await expect(leaf.getByRole('tab',{name:/^Состояния/})).toBeVisible();
});

test('panel split commits without a flight when animations are disabled',async({page})=>{
 await setup(page,false);const source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.locator('[data-dock-node="view"]'),a=(await source.boundingBox())!,b=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+Math.max(50,b.width*.2),b.y+b.height*.55,{steps:15});await expect(page.locator('.dock-drop-region.zone-active[data-dock-edge=left]')).toBeVisible();await page.mouse.up();
 const tab=page.getByRole('tab',{name:/^Состояния/}),leaf=tab.locator('xpath=ancestor::*[contains(@class,"dock-leaf")]');await expect(leaf).toHaveCSS('position','relative');await expect(page.locator('[data-dock-flight=true]')).toHaveCount(0);expect(await leaf.evaluate(el=>el.getAnimations().length)).toBe(0);
});

test('disabling motion during a panel flight restores the live panel in place',async({page})=>{
 await setup(page);await page.evaluate(()=>document.documentElement.style.setProperty('--editor-motion-panelMove-duration','1600ms'));await page.waitForTimeout(60);
 const source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.locator('[data-dock-node="view"]'),a=(await source.boundingBox())!,b=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+Math.max(50,b.width*.2),b.y+b.height*.55,{steps:15});await page.mouse.up();
 const leaf=page.locator('[data-dock-tab=states]:not([data-dock-flight])').locator('xpath=ancestor::*[contains(@class,"dock-leaf")]');await expect(leaf).toHaveCSS('position','fixed');await page.evaluate(()=>document.documentElement.dataset.editorMotion='off');await expect(leaf).toHaveCSS('position','relative');await expect(leaf).toHaveCSS('pointer-events','auto');await expect(leaf.locator('.dock-panel-content')).toHaveCount(1);await expect(page.locator('[data-dock-flight=true]')).toHaveCount(0);
});


test('neighboring panel gradually makes room for a split',async({page})=>{
 await setup(page);await page.evaluate(()=>{document.documentElement.style.setProperty('--editor-motion-panelMove-duration','1800ms');document.documentElement.style.setProperty('--editor-motion-panelMove-easing','linear');});await page.waitForTimeout(60);
 const source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.locator('[data-dock-node="view"]'),a=(await source.boundingBox())!,before=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(before.x+Math.max(50,before.width*.2),before.y+before.height*.55,{steps:15});await expect(page.locator('.dock-drop-region.zone-active[data-dock-edge=left]')).toBeVisible();await page.mouse.up();
 const geometry=await target.evaluate(el=>{const anim=el.getAnimations().find(a=>(a.effect as KeyframeEffect).getKeyframes().some(f=>f.width));if(!anim)return null;anim.pause();anim.currentTime=0;const sample=()=>{const r=el.getBoundingClientRect();return {x:r.x,y:r.y,width:r.width,height:r.height};};const first=sample();const node=el as HTMLElement,old=node.style.pointerEvents;node.style.pointerEvents='auto';const hit=document.elementFromPoint(first.x+first.width*.1,first.y+first.height*.5);const unclipped=!!hit&&el.contains(hit);node.style.pointerEvents=old;anim.currentTime=900;const mid=sample();anim.currentTime=1799;const last=sample();return {first,mid,last,unclipped};});
 expect(geometry).not.toBeNull();expect(geometry!.unclipped).toBe(true);expect(geometry!.first.x).toBeCloseTo(before.x,0);expect(geometry!.first.width).toBeCloseTo(before.width,0);expect(geometry!.mid.x).toBeGreaterThan(geometry!.first.x+10);expect(geometry!.last.x).toBeGreaterThan(geometry!.mid.x+10);expect(geometry!.mid.width).toBeLessThan(geometry!.first.width-10);expect(geometry!.last.width).toBeLessThan(geometry!.mid.width-10);
});


test('panel geometry changes without stretching its content',async({page})=>{
 await setup(page);await page.evaluate(()=>{document.documentElement.style.setProperty('--editor-motion-panelMove-duration','1800ms');document.documentElement.style.setProperty('--editor-motion-panelMove-easing','linear');});await page.waitForTimeout(60);
 const source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.locator('[data-dock-node="view"]'),a=(await source.boundingBox())!,b=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+Math.max(50,b.width*.2),b.y+b.height*.55,{steps:15});await page.mouse.up();
 const result=await target.evaluate(el=>{const animation=el.getAnimations()[0];if(!animation)return null;animation.pause();animation.currentTime=0;const sample=()=>{const panel=el.getBoundingClientRect(),content=el.querySelector<HTMLElement>('.dock-panel-content')!,r=content.getBoundingClientRect();return {visualWidth:panel.width,layoutWidth:(el as HTMLElement).offsetWidth,contentVisual:r.width,contentLayout:content.offsetWidth};};const first=sample();animation.currentTime=900;const middle=sample();animation.currentTime=1799;return {first,middle,last:sample()};});
 expect(result).not.toBeNull();for(const r of [result!.first,result!.middle,result!.last]){expect(Math.abs(r.visualWidth-r.layoutWidth)).toBeLessThan(2);expect(Math.abs(r.contentVisual-r.contentLayout)).toBeLessThan(2);}expect(result!.first.layoutWidth).toBeGreaterThan(result!.middle.layoutWidth+10);expect(result!.middle.layoutWidth).toBeGreaterThan(result!.last.layoutWidth+10);
});

test('layout morphing remains behind the View dialog',async({page})=>{
 await setup(page);await page.evaluate(()=>{document.documentElement.style.setProperty('--editor-motion-panelMove-duration','3000ms');document.documentElement.style.setProperty('--editor-motion-tabMove-duration','3000ms');});await page.waitForTimeout(60);
 const source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.locator('[data-dock-node="view"]'),a=(await source.boundingBox())!,b=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+Math.max(50,b.width*.2),b.y+b.height*.55,{steps:15});await page.mouse.up();await page.getByRole('button',{name:'Вид',exact:true}).click();
 const dialog=page.getByRole('dialog',{name:'Вид',exact:true});await expect(dialog).toBeVisible();
 const layering=await dialog.evaluate(el=>{const r=el.getBoundingClientRect(),panels=Array.from(document.querySelectorAll<HTMLElement>('.dock-leaf')).filter(e=>e.getAnimations().length);for(const panel of panels)panel.style.pointerEvents='auto';const flights=Array.from(document.querySelectorAll<HTMLElement>('[data-dock-flight=true]'));for(const flight of flights)flight.style.pointerEvents='auto';const points=[[.2,.2],[.5,.5],[.8,.8]].map(([x,y])=>document.elementFromPoint(r.left+r.width*x,r.top+r.height*y));return {count:panels.length+flights.length,covered:points.every(p=>p&&el.contains(p))};});expect(layering.count).toBeGreaterThan(0);expect(layering.covered).toBe(true);
});

test('choosing a layout in View keeps both panel and tab flights under the dialog',async({page})=>{
 await setup(page);await page.evaluate(()=>{document.documentElement.style.setProperty('--editor-motion-panelMove-duration','2200ms');document.documentElement.style.setProperty('--editor-motion-tabMove-duration','2200ms');});await page.waitForTimeout(60);
 const source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.locator('[data-dock-node="view"]'),a=(await source.boundingBox())!,b=(await target.boundingBox())!;
 await page.mouse.move(a.x+a.width/2,a.y+a.height/2);await page.mouse.down();await page.mouse.move(b.x+Math.max(50,b.width*.2),b.y+b.height*.55,{steps:15});await page.mouse.up();await expect(page.locator('[data-dock-tab=states]:not([data-dock-flight])').locator('xpath=ancestor::*[contains(@class,"dock-leaf")]')).toHaveCSS('position','relative');
 await page.getByRole('button',{name:'Вид',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Вид',exact:true});await dialog.getByLabel('Раскладка',{exact:true}).selectOption('standard');
 await expect.poll(()=>page.locator('.dock-leaf').evaluateAll(elements=>elements.reduce((n,e)=>n+e.getAnimations().length,0))).toBeGreaterThan(0);
 const result=await dialog.evaluate(el=>{const r=el.getBoundingClientRect(),panels=[...document.querySelectorAll<HTMLElement>('.dock-leaf')].filter(e=>e.getAnimations().length),flights=[...document.querySelectorAll<HTMLElement>('[data-dock-flight=true]')];for(const item of [...panels,...flights])item.style.pointerEvents='auto';const hits=[[.2,.2],[.5,.5],[.8,.8]].map(([x,y])=>document.elementFromPoint(r.left+r.width*x,r.top+r.height*y));return {panels:panels.length,flights:flights.length,above:hits.every(hit=>hit&&el.contains(hit))};});expect(result.panels).toBeGreaterThan(0);expect(result.above).toBe(true);
});

test('dock suggestions fade in, crossfade on zone changes and fade out without delaying drop',async({page})=>{
 await setup(page);await page.evaluate(()=>{document.documentElement.style.setProperty('--editor-motion-suggest-duration','1200ms');document.documentElement.style.setProperty('--editor-motion-suggest-easing','linear');});await page.waitForTimeout(80);
 const transfer=await page.evaluateHandle(()=>new DataTransfer()),source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.locator('[data-dock-node="view"]'),box=(await target.boundingBox())!;
 await source.dispatchEvent('dragstart',{dataTransfer:transfer});await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width*.2,clientY:box.y+box.height*.5});
 const preview=page.locator('.dock-preview:not([data-suggest-exit])');await expect(preview).toHaveCount(1);
 const entrance=await preview.evaluate(el=>{const animation=el.getAnimations().find(a=>a instanceof CSSAnimation)!;animation.pause();animation.currentTime=0;const first=Number(getComputedStyle(el).opacity);animation.currentTime=600;return {first,mid:Number(getComputedStyle(el).opacity)};});expect(entrance.first).toBeLessThan(.05);expect(entrance.mid).toBeGreaterThan(.4);expect(entrance.mid).toBeLessThan(.6);await preview.evaluate(el=>{el.getAnimations()[0].currentTime=1200;});await page.waitForTimeout(50);
 await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width*.8,clientY:box.y+box.height*.5});await expect(page.locator('.dock-drop-region.zone-active[data-dock-edge=right]')).toHaveCount(1);await expect(page.locator('.dock-preview[data-suggest-exit]')).toHaveCount(1);
 const fade=await page.locator('.dock-preview[data-suggest-exit]').evaluate(el=>{const animation=el.getAnimations()[0];animation.pause();animation.currentTime=600;return {opacity:Number(getComputedStyle(el).opacity),pointer:getComputedStyle(el).pointerEvents,hidden:el.getAttribute('aria-hidden')};});expect(fade.opacity).toBeGreaterThan(.4);expect(fade.opacity).toBeLessThan(.6);expect(fade.pointer).toBe('none');expect(fade.hidden).toBe('true');
 await target.dispatchEvent('drop',{dataTransfer:transfer,clientX:box.x+box.width*.8,clientY:box.y+box.height*.5});await expect(page.locator('[data-dock-tab=states]:not([data-dock-flight])')).toHaveCount(1);await expect(preview).toHaveCount(0);await expect.poll(()=>page.locator('.dock-preview[data-suggest-exit]').count()).toBeGreaterThan(0);
});

test('disabled suggestion motion leaves no fading visual and reduced motion cancels exits',async({page})=>{
 await setup(page);const transfer=await page.evaluateHandle(()=>new DataTransfer()),source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.locator('[data-dock-node="view"]'),box=(await target.boundingBox())!;
 await page.evaluate(()=>document.documentElement.style.setProperty('--editor-motion-suggest-duration','0ms'));await page.waitForTimeout(50);await source.dispatchEvent('dragstart',{dataTransfer:transfer});await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width*.2,clientY:box.y+box.height*.5});await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width*.8,clientY:box.y+box.height*.5});expect(await page.locator('[data-suggest-exit]').count()).toBe(0);
 await page.evaluate(()=>document.documentElement.style.setProperty('--editor-motion-suggest-duration','1200ms'));await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width*.2,clientY:box.y+box.height*.5});await expect.poll(()=>page.locator('[data-suggest-exit]').count()).toBeGreaterThan(0);await page.emulateMedia({reducedMotion:'reduce'});await expect(page.locator('[data-suggest-exit]')).toHaveCount(0);expect(await page.locator('.dock-preview').evaluate(el=>el.getAnimations().length)).toBe(0);
});

test('reset animation settings restores defaults without changing saving settings',async({page,context})=>{
 await setup(page);await page.getByRole('button',{name:'Параметры',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await dialog.getByLabel('Автоматически сохранять файл').uncheck();await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();
 await dialog.getByLabel('Режим переключения вкладок').selectOption('swipe');await dialog.getByLabel('Длительность: Предпросмотр встраивания').fill('940');await dialog.getByLabel('Кривая: Предпросмотр встраивания').selectOption('linear');await dialog.getByLabel('Анимации редактора',{exact:true}).uncheck();await dialog.getByRole('button',{name:'Сбросить анимации по умолчанию'}).click();
 await expect(dialog.getByLabel('Анимации редактора',{exact:true})).toBeChecked();await expect(dialog.getByLabel('Режим переключения вкладок')).toHaveValue('fading');await expect(dialog.getByLabel('Длительность: Предпросмотр встраивания')).toHaveValue('180');await expect(dialog.getByLabel('Кривая: Предпросмотр встраивания')).toHaveValue('in-out');await dialog.getByRole('tab',{name:'Автосохранение',exact:true}).click();await expect(dialog.getByLabel('Автоматически сохранять файл')).not.toBeChecked();
 const saved=await page.evaluate(()=>JSON.parse(localStorage.getItem('yappy.editor-preferences.v1')!));expect(saved.autosave).toBe(false);expect(saved.animations).toBe(true);expect(saved.motion.suggest.ms).toBe(180);expect(saved.tabTransition).toBe('fading');
 const reopened=await context.newPage();await reopened.goto('/');await expect(reopened.locator('.tree-row')).toHaveCount(10);await reopened.getByRole('button',{name:'Параметры',exact:true}).click();const settings=reopened.getByRole('dialog',{name:'Параметры приложения'});await expect(settings.getByLabel('Автоматически сохранять файл')).not.toBeChecked();await settings.getByRole('tab',{name:'Анимации',exact:true}).click();await expect(settings.getByLabel('Длительность: Предпросмотр встраивания')).toHaveValue('180');await expect(settings.getByLabel('Режим переключения вкладок')).toHaveValue('fading');await reopened.close();
});

test('an interrupted suggestion entrance fades from its current opacity without a flash',async({page})=>{
 await setup(page);await page.evaluate(()=>{document.documentElement.style.setProperty('--editor-motion-suggest-duration','1400ms');document.documentElement.style.setProperty('--editor-motion-suggest-easing','linear');});await page.waitForTimeout(60);
 const transfer=await page.evaluateHandle(()=>new DataTransfer()),source=page.getByRole('tab',{name:/^Состояния/}).locator('..'),target=page.locator('[data-dock-node="view"]'),box=(await target.boundingBox())!;
 await source.dispatchEvent('dragstart',{dataTransfer:transfer});await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width*.2,clientY:box.y+box.height*.5});const preview=page.locator('.dock-preview:not([data-suggest-exit])');await expect(preview).toHaveCount(1);await preview.evaluate(el=>{const a=el.getAnimations()[0];a.pause();a.currentTime=350;});await page.waitForTimeout(60);
 await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width*.8,clientY:box.y+box.height*.5});const exit=page.locator('.dock-preview[data-suggest-exit]');await expect(exit).toHaveCount(1);const start=await exit.evaluate(el=>{const a=el.getAnimations()[0];a.pause();a.currentTime=0;return Number(getComputedStyle(el).opacity);});expect(start).toBeGreaterThan(.2);expect(start).toBeLessThan(.3);
});
