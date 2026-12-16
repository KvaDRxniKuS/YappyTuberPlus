import {test,expect,type Page} from '@playwright/test';
async function tabAction(page:Page,name:string,which:'first'|'last'='first'){
 const title=name.slice(name.indexOf(':')+1).trim();const tabs=page.getByRole('tab',{name:new RegExp('^'+title)});await tabs[which]().click({button:'right'});await page.getByRole('button',{name,exact:true}).click();
}
async function open(page:Page){await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);await expect(page.getByRole('tab',{name:'Сцена',exact:true})).toBeVisible();}
test('View hides and restores panel batches, creates copies and keeps Standard immutable',async({page})=>{
 const errors:string[]=[];page.on('pageerror',e=>errors.push(e.message));await open(page);
 await page.getByRole('button',{name:'Вид',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Вид',exact:true});
 await expect(dialog.getByLabel('Имя раскладки')).toBeDisabled();await expect(dialog.getByRole('button',{name:'Удалить раскладку'})).toBeDisabled();
 await dialog.getByRole('button',{name:'Панели: Сцена',exact:true}).click();await expect(page.getByRole('tab',{name:'Сцена',exact:true})).toHaveCount(0);
 await dialog.getByRole('button',{name:'Панели: Сцена',exact:true}).click();await expect(page.locator('.scene-viewport')).toBeVisible();
 await dialog.getByRole('button',{name:'Копия авто: Глобальные',exact:true}).click();await expect(page.getByRole('tab',{name:'Глобальные',exact:true})).toHaveCount(2);
 await dialog.getByLabel('Раскладка',{exact:true}).selectOption('standard');await expect(page.getByRole('tab',{name:'Глобальные',exact:true})).toHaveCount(1);expect(errors).toEqual([]);
});
test('a parked script retains its CodeMirror DOM and draft while switching tabs',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();const editor=page.locator('.cm-content:visible');await expect(editor).toBeVisible();
 await editor.evaluate(el=>(el as HTMLElement).dataset.identity='original');await editor.click();await page.keyboard.press('Control+End');await page.keyboard.insertText('\n// restored_draft');
 await page.getByRole('tab',{name:/Поведение/}).click();await page.getByRole('tab',{name:/Скрипт объекта/}).click();await expect(editor).toHaveAttribute('data-identity','original');await expect(editor).toContainText('restored_draft');
});
test('user profiles autosave layout edits and support explicit create rename select and delete',async({page})=>{
 await open(page);await page.getByRole('button',{name:'Вид',exact:true}).click();let dialog=page.getByRole('dialog',{name:'Вид',exact:true});
 await dialog.getByRole('button',{name:'Создать раскладку'}).click();await dialog.getByLabel('Имя раскладки').fill('Saved');await dialog.getByLabel('Имя раскладки').press('Enter');
 const id=await dialog.getByLabel('Раскладка',{exact:true}).inputValue();await dialog.getByRole('button',{name:'Панели: Объекты',exact:true}).click();await expect(page.getByRole('tab',{name:'Объекты',exact:true})).toHaveCount(0);
 await dialog.getByLabel('Раскладка',{exact:true}).selectOption('standard');await expect(page.getByRole('tab',{name:'Объекты',exact:true})).toBeVisible();await page.reload();
 await page.getByRole('button',{name:'Вид',exact:true}).click();dialog=page.getByRole('dialog',{name:'Вид',exact:true});await dialog.getByLabel('Раскладка',{exact:true}).selectOption(id);await expect(page.getByRole('tab',{name:'Объекты',exact:true})).toHaveCount(0);await expect(dialog.getByLabel('Имя раскладки')).toHaveValue('Saved');
 await dialog.getByRole('button',{name:'Удалить раскладку'}).click();await expect(dialog.getByLabel('Раскладка',{exact:true}).locator(`option[value="${id}"]`)).toHaveCount(0);
});

test('a detached script is only an owner-backed view and returns pending text',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();const opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');const view=await opened;
 await expect(view.locator('.cm-content')).toBeVisible();await expect(view.locator('.topbar')).toHaveCount(0);await view.locator('.cm-content').click();await view.keyboard.press('Control+End');await view.keyboard.insertText('\n// linked_owner_text');await view.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();await page.getByRole('tab',{name:/Скрипт объекта/}).click();await expect(page.locator('.cm-content:visible')).toContainText('linked_owner_text');
});

test('linked layout copies remain in one host and return as a group',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();const opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');const view=await opened;
 await expect(view.locator('.cm-content')).toBeVisible();await tabAction(view,'Копия: Скрипт объекта');await expect(view.getByRole('tab',{name:/Скрипт объекта/})).toHaveCount(2);
 await view.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();await expect(page.getByRole('tab',{name:/Скрипт объекта/})).toHaveCount(2);
});

test('object context menu opens a pinned reference and hides it outside the gear list',async({page})=>{
 await open(page);await page.locator('.tree-row').first().click({button:'right'});const opened=page.waitForEvent('popup');await page.getByRole('button',{name:'Скрипт объекта',exact:true}).click();const view=await opened;
 await expect(view.locator('.cm-content')).toBeVisible();await expect(view.getByLabel('Объект закреплённой панели')).toContainText('Персонаж');await page.bringToFront();await page.locator('.tree-row').filter({hasText:'Тело'}).click();await expect(view.getByLabel('Объект закреплённой панели')).toContainText('Персонаж');await view.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();await expect(page.getByRole('tab',{name:/Скрипт объекта.*📌/})).toHaveCount(1);
});

test('cross-window tab drop flushes source and destination before moving membership',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();const opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');const view=await opened;await expect(view.locator('.cm-content')).toBeVisible();
 await page.bringToFront();const transfer=await page.evaluateHandle(()=>new DataTransfer());await page.getByRole('tab',{name:/Состояния/}).dispatchEvent('dragstart',{dataTransfer:transfer});
 await view.bringToFront();const leaf=view.locator('.dock-leaf').first();
 const header=leaf.locator('.dock-tabs'),head=(await header.boundingBox())!,last=(await header.locator('[data-dock-tab]').last().boundingBox())!;
 await expect(async()=>{await header.dispatchEvent('dragover',{clientX:last.x+last.width-2,clientY:head.y+head.height/2});await expect(view.locator('.dock-tabs-drop-target')).toBeVisible();}).toPass({timeout:5000});
 await header.dispatchEvent('drop',{clientX:last.x+last.width-2,clientY:head.y+head.height/2});await expect(view.getByRole('tab',{name:/Состояния/})).toHaveCount(1);await expect(page.getByRole('tab',{name:/Состояния/})).toHaveCount(0);
 await view.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();await expect(page.getByRole('tab',{name:/Состояния/})).toHaveCount(1);
});

test('ambient scene capture stays in owner after hiding every Scene panel',async({page})=>{
 await open(page);await page.getByRole('button',{name:'Вид',exact:true}).click();await page.getByRole('dialog',{name:'Вид',exact:true}).getByRole('button',{name:'Панели: Сцена',exact:true}).click();
 const sample=await page.evaluate(async()=>{const path='/src/render/sceneSample.ts';const {sceneSampler}=await import(path);sceneSampler.request();return sceneSampler.sample({x:.5,y:.5,size:.5});});expect(sample).not.toBeNull();
});

test('physics test controls in a linked module view are written to the owner singleton',async({page})=>{
 await open(page);await expect.poll(()=>page.evaluate(()=>localStorage.getItem('yappytuberplus.preset.v2'))).not.toBeNull();
 const key=await page.evaluate(async()=>{const path='/src/modules/physics.ts';const {newPhysicsChain}=await import(path);const p=JSON.parse(localStorage.getItem('yappytuberplus.preset.v2')!);const chain=newPhysicsChain();p.modules.push({name:'sim',type:'physics',enabled:true,source:'manual',config:{chains:[chain]}});localStorage.setItem('yappytuberplus.preset.v2',JSON.stringify(p));return `sim.${chain.name}`;});
 await page.reload();await page.getByRole('tab',{name:'Модули',exact:true}).click();const opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Модули','first');const view=await opened;await expect(view.locator('.physics-preview')).toBeVisible();
 await view.evaluate(async key=>{const path='/src/modules/physics.ts';const {physicsTest}=await import(path);physicsTest.set(key,{x:23,y:41,rotation:12,xyEnabled:true});},key);
 await expect.poll(()=>page.evaluate(async key=>{const path='/src/modules/physics.ts';const {physicsTest}=await import(path);return physicsTest.get(key)?.x;},key)).toBe(23);
});

test('a host that never starts returns its panels after the startup deadline',async({page})=>{
 await page.clock.install();await open(page);await page.context().route('**/*linkedPanel=*',route=>route.fulfill({status:200,contentType:'text/html',body:'<html><body>Host failed to start</body></html>'}));await page.getByRole('tab',{name:/Скрипт объекта/}).click();const opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');const child=await opened;await child.waitForLoadState('domcontentloaded');await expect(child.locator('body')).toContainText('Host failed to start');await page.bringToFront();await expect(page.getByRole('tab',{name:/Скрипт объекта/})).toHaveCount(0);await expect(page.getByRole('status',{name:'Подключение окна'})).toBeVisible();await page.clock.fastForward(20000);await expect(page.getByRole('tab',{name:/Скрипт объекта/})).toBeVisible();await expect(page.getByRole('alert')).toContainText('Панели возвращены');
});

test('scene camera and script cursor survive a linked-window round trip',async({page})=>{
 await open(page);const canvas=page.locator('.scene-viewport canvas').first();await canvas.hover();await page.mouse.wheel(0,-180);
 const camera=await page.evaluate(()=>JSON.parse(localStorage.getItem('yappy.panel-ui.scene')!)['scene.view'].camera);
 let opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Сцена');let view=await opened;await expect(view.locator('.scene-viewport')).toBeVisible();
 await expect.poll(()=>view.evaluate(()=>JSON.parse(localStorage.getItem('yappy.panel-ui.scene')!)['scene.view'].camera)).toEqual(camera);await view.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();await page.getByRole('tab',{name:/Скрипт объекта/}).click();
 await page.locator('.cm-content:visible').click();await page.keyboard.press('Control+Home');await page.keyboard.press('ArrowRight');await page.keyboard.press('ArrowRight');
 const key=await page.evaluate(()=>Object.keys(JSON.parse(localStorage.getItem('yappy.panel-ui.object')!)).find(k=>k.endsWith(':view'))!);
 const cursor=await page.evaluate(key=>JSON.parse(localStorage.getItem('yappy.panel-ui.object')!)[key].anchor,key);opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');view=await opened;await expect(view.locator('.cm-content')).toBeVisible();await expect.poll(()=>view.evaluate(key=>JSON.parse(localStorage.getItem('yappy.panel-ui.object')!)[key].anchor,key)).toBe(cursor);
});

test('mesh and state-key clipboards are shared with linked windows without sharing mutable data',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();const opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');const view=await opened;await expect(view.locator('.cm-content')).toBeVisible();
 await page.evaluate(async()=>{const clipPath='/src/engine/artMeshClipboard.ts',meshPath='/src/engine/artDeformation.ts',statePath='/src/engine/stateKeyActions.ts';const {holdArtMesh}=await import(clipPath),{generateRegularArt}=await import(meshPath),{copyStateKey}=await import(statePath);holdArtMesh({width:100,height:100,artMesh:generateRegularArt(2,2,100,100),artPose:{}} as any);copyStateKey({at:.25,pose:{x:7}});});
 const result=await view.evaluate(async()=>{const clipPath='/src/engine/artMeshClipboard.ts',statePath='/src/engine/stateKeyActions.ts';const {heldArtMesh}=await import(clipPath),{heldStateKey}=await import(statePath);const first=heldArtMesh();first.mesh.vertices.length=0;return {vertices:heldArtMesh().mesh.vertices.length,key:heldStateKey()};});expect(result.vertices).toBe(4);expect(result.key.pose.x).toBe(7);
});

test('module filter survives detaching and returning without leaking into a copy',async({page})=>{
 await open(page);await page.getByRole('tab',{name:'Модули',exact:true}).click();
 const search=page.getByRole('textbox',{name:'Поиск по модулям и входам',exact:true});await search.fill('mouse');
 await tabAction(page,'Копия: Модули');await expect(search).toHaveValue('');
 await page.getByRole('tab',{name:'Модули',exact:true}).first().click();await expect(search).toHaveValue('mouse');
 const opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Модули','first');const child=await opened;
 await expect(child.getByPlaceholder('Поиск по модулям и входам')).toHaveValue('mouse');await child.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();
 await expect(search).toHaveValue('mouse');await page.reload();await expect(search).toHaveValue('mouse');
});

test('a stale script draft offers explicit recovery after reopening',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();
 const editor=page.locator('.cm-content:visible');await editor.click();await page.keyboard.press('ArrowRight');
 const draft='x = 17\n// recovered_explicitly';
 await page.addInitScript(text=>{if(sessionStorage.getItem('conflict-seeded'))return;sessionStorage.setItem('conflict-seeded','1');const key='yappy.panel-ui.object';const ui=JSON.parse(localStorage.getItem(key)??'{}');const view=Object.keys(ui).find(k=>k.startsWith('script:')&&k.endsWith(':view'));if(!view)throw new Error('Missing persisted script view');ui[view]={...ui[view],base:'// stale_base',text};localStorage.setItem(key,JSON.stringify(ui));},draft);
 await page.reload();const recovery=page.getByRole('region',{name:'Сохранённый черновик'});await expect(recovery).toBeVisible();await expect(editor).not.toContainText('recovered_explicitly');
 await recovery.getByText('Показать черновик').click();await expect(page.getByLabel('Текст сохранённого черновика')).toHaveValue(draft);
 await recovery.getByRole('button',{name:'Восстановить черновик',exact:true}).click();await expect(editor).toContainText('recovered_explicitly');await expect(recovery).toHaveCount(0);
 await page.keyboard.press('Control+s');await expect.poll(()=>page.evaluate(()=>localStorage.getItem('yappytuberplus.preset.v2'))).toContain('recovered_explicitly');await page.reload();await expect(editor).toContainText('recovered_explicitly');await expect(recovery).toHaveCount(0);
});

test('linked view reports owner silence and recovers without losing its script cursor',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();const opened=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');const child=await opened;
 const editor=child.locator('.cm-content');await expect(editor).toBeVisible();await editor.click();await child.keyboard.press('Control+Home');await child.keyboard.press('ArrowRight');
 const status=child.getByRole('status',{name:'Связь с редактором'});await expect(status).toHaveCount(0);
 await page.evaluate(()=>{const original=BroadcastChannel.prototype.postMessage;BroadcastChannel.prototype.postMessage=function(message){if(!(window as any).__pauseOwnerMessages)return original.call(this,message);};(window as any).__pauseOwnerMessages=true;});
 await child.clock.install();await child.clock.fastForward(10000);await expect(status).toBeVisible();await expect(editor).toBeVisible();
 await page.evaluate(()=>(window as any).__pauseOwnerMessages=false);await expect(status).toHaveCount(0);
 await expect.poll(()=>child.evaluate(()=>JSON.parse(localStorage.getItem('yappy.panel-ui.object')??'{}')['script:character:view']?.anchor)).toBe(1);
 await child.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();await expect(page.getByRole('tab',{name:/Скрипт объекта/})).toBeVisible();
});

test('dock drag never advertises text and drop capture shields CodeMirror',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();
 const editor=page.locator('.cm-content:visible'),before=await editor.textContent();
 const transfer=await page.evaluateHandle(()=>new DataTransfer());
 await page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..').dispatchEvent('dragstart',{dataTransfer:transfer});
 expect(await transfer.evaluate(dt=>[...dt.types])).toEqual(['application/x-yappy-dock']);
 // A text editor must not get an opportunity to insert even a legacy text payload.
 await transfer.evaluate(dt=>dt.setData('text/plain','globals'));
 await editor.evaluate(el=>{el.setAttribute('data-shield-editor','yes');el.addEventListener('drop',()=>el.setAttribute('data-unwanted-drop','yes'));});
 await editor.dispatchEvent('dragover',{dataTransfer:transfer,clientX:1100,clientY:450});
 await editor.dispatchEvent('drop',{dataTransfer:transfer,clientX:1100,clientY:450});
 const original=page.locator('.cm-content[data-shield-editor]');await expect(original).not.toHaveAttribute('data-unwanted-drop','yes');await expect(original).toHaveText(before!);
 await expect(page.locator('.dock-preview')).toHaveCount(0);
 await page.getByRole('tab',{name:/Поведение/}).click();await page.getByRole('tab',{name:/Скрипт объекта/}).click();await expect(original).toBeVisible();
});

test('linked non-text Undo and Redo operate on the sole owner history',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();const popup=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');const child=await popup;
 const editor=child.locator('.cm-content');await expect(editor).toBeVisible();await editor.click();await child.keyboard.press('Control+End');await child.keyboard.insertText('\n// owner_history_probe');await child.keyboard.press('Control+s');
 const script=()=>page.evaluate(()=>JSON.parse(localStorage.getItem('yappytuberplus.preset.v2')??'{}').objects?.[0]?.script??'');
 await expect.poll(script).toContain('owner_history_probe');await child.locator('.linked-panel-title b').click();await child.keyboard.press('Control+z');await expect.poll(script).not.toContain('owner_history_probe');
 await child.keyboard.press('Control+Shift+z');await expect.poll(script).toContain('owner_history_probe');await expect(editor).toContainText('owner_history_probe');
});

test('reloading a connected linked host receives a fresh layout even when owner data is unchanged',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();const popup=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');const child=await popup;
 await expect(child.locator('.cm-content')).toBeVisible();await child.reload();await expect(child.locator('.cm-content')).toBeVisible();
 await child.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();await expect(page.getByRole('tab',{name:/Скрипт объекта/})).toBeVisible();
});

test('dragging within a tab header inserts before the hovered tab instead of appending',async({page})=>{
 await open(page);const transfer=await page.evaluateHandle(()=>new DataTransfer());
 await page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..').dispatchEvent('dragstart',{dataTransfer:transfer});
 await expect(page.locator('.dock-tabs-drop-target')).toHaveCount(1);await expect(page.locator('.dock-drop-zones, .dock-outer-zones')).toHaveCount(0);
 const target=page.getByRole('tab',{name:/^Состояния/}),box=(await target.boundingBox())!;
 await target.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+2,clientY:box.y+box.height/2});await expect(page.locator('.dock-insert-marker')).toHaveCount(1);await expect(page.locator('.dock-tabs-drop-target')).toHaveCount(1);await expect(page.locator('.dock-drop-zones, .dock-outer-zones')).toHaveCount(0);
 await target.dispatchEvent('drop',{dataTransfer:transfer,clientX:box.x+2,clientY:box.y+box.height/2});
 const tabs=page.locator('[data-dock-node="details"] [role="tab"]');await expect(tabs.nth(1)).toHaveText('Глобальные');await expect(tabs.nth(2)).toContainText('Состояния');await expect(page.locator('.dock-insert-marker')).toHaveCount(0);
});

test('a completed drag cannot clear a new drag and preview leaves a non-hovered window',async({page})=>{
 await page.clock.install();await open(page);const transfer=await page.evaluateHandle(()=>new DataTransfer()),tab=page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..'),leaf=page.locator('[data-dock-node="view"]'),box=(await leaf.boundingBox())!;
 await tab.dispatchEvent('dragstart',{dataTransfer:transfer});await tab.dispatchEvent('dragend',{dataTransfer:transfer});await tab.dispatchEvent('dragstart',{dataTransfer:transfer});await page.clock.fastForward(1200);
 await leaf.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width/2,clientY:box.y+box.height*.25});await expect(page.locator('.dock-preview')).toBeVisible();
 await page.locator('.dock-workspace').dispatchEvent('dragleave',{relatedTarget:null});await expect(page.locator('.dock-preview')).toHaveCount(0);
 await leaf.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width/2,clientY:box.y+box.height*.25});await leaf.dispatchEvent('drop',{dataTransfer:transfer});await expect(page.locator('.dock-preview')).toHaveCount(0);
});

test('View family toggles distinguish pinned copies and restore only the last whole-block batch',async({page})=>{
 await open(page);await page.getByRole('button',{name:'Вид',exact:true}).click();const dialog=page.getByRole('dialog',{name:'Вид',exact:true}),tabs=page.getByRole('tab',{name:/^Поведение/});
 await dialog.getByRole('button',{name:'Поведение: фикс',exact:true}).click();await expect(tabs).toHaveCount(2);await dialog.getByRole('button',{name:'Копия фикс: Поведение',exact:true}).click();await expect(tabs).toHaveCount(3);
 const whole=dialog.getByRole('button',{name:'Панели: Поведение',exact:true});await whole.click();await expect(tabs).toHaveCount(0);await whole.click();await expect(tabs).toHaveCount(3);
 await dialog.getByRole('button',{name:'Поведение: фикс',exact:true}).click();await expect(tabs).toHaveCount(1);await whole.click();await expect(tabs).toHaveCount(0);await whole.click();await expect(tabs).toHaveCount(1);await expect(dialog.getByRole('button',{name:'Поведение: фикс',exact:true})).toHaveAttribute('aria-pressed','false');
});

test('View sees an automatic panel in a linked host and can hide and reopen it',async({page})=>{
 await open(page);await page.getByRole('tab',{name:/Скрипт объекта/}).click();const popup=page.waitForEvent('popup');await tabAction(page,'Отделить: Скрипт объекта');const child=await popup;await expect(child.locator('.cm-content')).toBeVisible();
 await page.bringToFront();await page.getByRole('button',{name:'Вид',exact:true}).click();const toggle=page.getByRole('button',{name:'Скрипт объекта: авто',exact:true});await expect(toggle).toHaveAttribute('aria-pressed','true');await toggle.click();await expect(toggle).toHaveAttribute('aria-pressed','false');
 const reopened=page.waitForEvent('popup');await toggle.click();const other=await reopened;await expect(other.locator('.cm-content')).toBeVisible();await expect(toggle).toHaveAttribute('aria-pressed','true');
});

 test('content center is a group target while split zones match the hovered edge',async({page})=>{
 await open(page);const transfer=await page.evaluateHandle(()=>new DataTransfer()),tab=page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..'),leaf=page.locator('[data-dock-node="view"]'),box=(await leaf.boundingBox())!;
 const tabs=await page.locator('[role=tab]').allTextContents();await tab.dispatchEvent('dragstart',{dataTransfer:transfer});
 await leaf.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width/2,clientY:box.y+box.height/2});await expect(page.locator('.dock-drop-region')).toHaveCount(5);await expect(page.locator('.dock-drop-region.zone-active')).toHaveAttribute('data-dock-edge','center');await expect(page.locator('.dock-preview')).toBeVisible();
 await leaf.dispatchEvent('drop',{dataTransfer:transfer,clientX:box.x+box.width/2,clientY:box.y+box.height/2});await expect(leaf.getByRole('tab',{name:'Глобальные',exact:true})).toHaveCount(1);
 const moved=page.getByRole('tab',{name:/^Состояния/}).locator('..');await moved.dispatchEvent('dragstart',{dataTransfer:transfer});await leaf.dispatchEvent('dragover',{dataTransfer:transfer,clientX:box.x+box.width/2,clientY:box.y+box.height*.25});await expect(page.locator('.dock-drop-region.zone-active')).toHaveAttribute('data-dock-edge','top');await expect(page.locator('.dock-preview')).toBeVisible();
});

test('header insertion marker follows tab gaps and far empty header is not a target',async({page})=>{
 await open(page);const transfer=await page.evaluateHandle(()=>new DataTransfer()),source=page.getByRole('tab',{name:'Сцена',exact:true}).locator('..'),header=page.locator('[data-dock-node="details"] .dock-tabs'),tabs=header.locator('[data-dock-tab]');
 await source.dispatchEvent('dragstart',{dataTransfer:transfer});const first=(await tabs.nth(0).boundingBox())!,second=(await tabs.nth(1).boundingBox())!,h=(await header.boundingBox())!,gap=(first.x+first.width+second.x)/2;
 await header.dispatchEvent('dragover',{dataTransfer:transfer,clientX:gap,clientY:h.y+h.height/2});const marker=page.locator('.dock-insert-marker');await expect(marker).toHaveCount(1);expect(Math.abs((await marker.boundingBox())!.x+1.5-gap)).toBeLessThanOrEqual(2);
 const last=(await tabs.last().boundingBox())!;await header.dispatchEvent('dragover',{dataTransfer:transfer,clientX:last.x+last.width+5,clientY:h.y+h.height/2});await expect(page.locator('.dock-insert-end')).toHaveCount(1);
 await tabs.evaluateAll(els=>els.forEach(el=>{(el as HTMLElement).style.width='20px';(el as HTMLElement).style.overflow='hidden';}));const shrunk=(await tabs.last().boundingBox())!;expect(h.x+h.width-shrunk.x-shrunk.width).toBeGreaterThan(40);await header.dispatchEvent('dragover',{dataTransfer:transfer,clientX:h.x+h.width-5,clientY:h.y+5});await expect(page.locator('.dock-tabs-drop-target')).toHaveCount(0);await expect(page.locator('.dock-outer-zones')).toBeVisible();await expect(page.locator('.dock-outer-region.zone-active')).toHaveCount(1);
});
test('outer 22px target shows the actual edge and header keeps priority',async({page})=>{
 await open(page);const source=page.getByRole('tab',{name:'Глобальные',exact:true}).locator('..'),transfer=await page.evaluateHandle(()=>new DataTransfer()),workspace=page.locator('.dock-workspace'),box=(await workspace.boundingBox())!;await source.dispatchEvent('dragstart',{dataTransfer:transfer});
 const target=page.locator('[data-dock-node="view"]'),point={clientX:box.x+18,clientY:box.y+box.height*.65};await target.dispatchEvent('dragover',{dataTransfer:transfer,...point});await expect(page.locator('.dock-outer-region.zone-active')).toHaveAttribute('data-outer-edge','left');await expect(page.locator('.dock-preview')).toBeVisible();
 const header=page.locator('[data-dock-node="details"] .dock-tabs'),h=(await header.boundingBox())!;await header.dispatchEvent('dragover',{dataTransfer:transfer,clientX:h.x+5,clientY:h.y+h.height/2});await expect(page.locator('.dock-outer-zones,.dock-drop-zones')).toHaveCount(0);
});
