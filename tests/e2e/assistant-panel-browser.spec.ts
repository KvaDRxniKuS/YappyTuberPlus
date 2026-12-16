import {test,expect} from '@playwright/test';
test('assistant panel manages multiple project chats and preserves them on reload',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 await page.getByRole('tab',{name:'Ассистент',exact:true}).click();const panel=page.locator('.assistant-panel');await expect(panel).toContainText('Подключение к модели пока не реализовано');
 await panel.getByRole('button',{name:'Создать чат'}).click();await panel.getByLabel('Имя чата').fill('Риг');await expect(panel.locator('select option')).toHaveText(['Риг']);
 await panel.getByRole('button',{name:'Создать чат'}).click();await panel.getByLabel('Имя чата').fill('Раскладка');await expect(panel.locator('select option')).toHaveText(['Риг','Раскладка']);
 await expect.poll(()=>page.evaluate(()=>JSON.parse(localStorage.getItem('yappytuberplus.preset.v2')??'{}').assistant?.chats?.length)).toBe(2);await page.reload();await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('tab',{name:'Ассистент',exact:true}).click();await expect(panel.locator('select option')).toHaveText(['Риг','Раскладка']);
 await panel.getByLabel('Имя чата').fill('Модель');await expect(panel.locator('select option')).toHaveText(['Модель','Раскладка']);
 page.once('dialog',dialog=>dialog.accept());await panel.getByRole('button',{name:'Удалить чат'}).click();await expect(panel.locator('select option')).toHaveText(['Раскладка']);
});

test('unknown assistant data is read-only and not silently replaced',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);await expect.poll(()=>page.evaluate(()=>!!localStorage.getItem('yappytuberplus.preset.v2'))).toBe(true);await page.evaluate(()=>{const key='yappytuberplus.preset.v2',p=JSON.parse(localStorage.getItem(key)!);p.assistant={version:99,future:['данные']};localStorage.setItem(key,JSON.stringify(p));});await page.reload();await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('tab',{name:'Ассистент',exact:true}).click();await expect(page.locator('.assistant-panel')).toContainText('редактирование отключено');expect(await page.evaluate(()=>JSON.parse(localStorage.getItem('yappytuberplus.preset.v2')!).assistant)).toEqual({version:99,future:['данные']});
});

test('a detached assistant edits the single owner project and survives return',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);const tab=page.getByRole('tab',{name:'Ассистент',exact:true});await tab.click();await tab.click({button:'right'});const popup=page.waitForEvent('popup');await page.getByRole('button',{name:'Отделить: Ассистент',exact:true}).click();const child=await popup;const panel=child.locator('.assistant-panel');await expect(panel).toBeVisible();await panel.getByRole('button',{name:'Создать чат'}).click();await panel.getByLabel('Имя чата').fill('Общий');await expect(panel.locator('select option')).toHaveText(['Общий']);await expect.poll(()=>page.evaluate(()=>JSON.parse(localStorage.getItem('yappytuberplus.preset.v2')??'{}').assistant?.chats?.[0]?.title)).toBe('Общий');
 await child.getByRole('button',{name:'Вернуть в редактор'}).click();await page.bringToFront();await page.getByRole('tab',{name:'Ассистент',exact:true}).click();await expect(page.locator('.assistant-panel select option')).toHaveText(['Общий']);
});

test('name draft is flushed when switching chats and returning a detached panel',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);const tab=page.getByRole('tab',{name:'Ассистент',exact:true});await tab.click();const panel=page.locator('.assistant-panel');
 await panel.getByRole('button',{name:'Создать чат'}).click();await panel.getByLabel('Имя чата').fill('Первый');await panel.getByRole('button',{name:'Создать чат'}).click();await expect(panel.locator('select option')).toHaveText(['Первый','Новый чат 2']);
 await panel.getByLabel('Имя чата').fill('Второй');await panel.getByLabel('Чат ассистента').selectOption({label:'Первый'});await expect(panel.locator('select option')).toHaveText(['Первый','Второй']);
 await tab.click({button:'right'});const popup=page.waitForEvent('popup');await page.getByRole('button',{name:'Отделить: Ассистент',exact:true}).click();const child=await popup;const detached=child.locator('.assistant-panel');await expect(detached).toBeVisible();await detached.getByLabel('Имя чата').fill('Без потерь');await child.getByRole('button',{name:'Вернуть в редактор'}).click();await page.bringToFront();await page.getByRole('tab',{name:'Ассистент',exact:true}).click();await expect(page.locator('.assistant-panel select option')).toHaveText(['Без потерь','Второй']);
});

test('saved queue opens paused and an individual waiting task can be cancelled',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);await expect.poll(()=>page.evaluate(()=>!!localStorage.getItem('yappytuberplus.preset.v2'))).toBe(true);
 await page.evaluate(()=>{const key='yappytuberplus.preset.v2',p=JSON.parse(localStorage.getItem(key)!);p.assistant={version:1,queuePaused:false,chats:[{id:'c',title:'Риг',messages:[]}],tasks:[{id:'t1',chatId:'c',request:'Первая',status:'running',createdAt:'now',steps:[{id:'s',text:'Проверка',status:'running'}]},{id:'t2',chatId:'c',request:'Вторая',status:'queued',createdAt:'now',steps:[]}],changelog:[],events:[]};localStorage.setItem(key,JSON.stringify(p));});
 await page.reload();await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('tab',{name:'Ассистент',exact:true}).click();const panel=page.locator('.assistant-panel');await panel.getByRole('button',{name:'Роадмап'}).click();await expect(panel.getByRole('status')).toContainText('Очередь приостановлена');await expect(panel.getByRole('region',{name:'Задача: Первая'})).toContainText('Приостановлена');await panel.getByRole('region',{name:'Задача: Вторая'}).getByRole('button',{name:'Отменить задачу'}).click();await expect(panel.getByRole('region',{name:'Задача: Вторая'})).toContainText('Отменена');await expect(panel.getByRole('region',{name:'Задача: Первая'})).toContainText('Приостановлена');
 await expect.poll(()=>page.evaluate(()=>JSON.parse(localStorage.getItem('yappytuberplus.preset.v2')!).assistant.tasks[1].status)).toBe('cancelled');
});

test('undo and redo of rig changes do not erase later assistant chats',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);const name=page.locator('.preset-identity input'),initial=await name.inputValue();await name.fill('Изменённый риг');
 await page.getByRole('tab',{name:'Ассистент',exact:true}).click();const panel=page.locator('.assistant-panel');await panel.getByRole('button',{name:'Создать чат'}).click();await panel.getByLabel('Имя чата').fill('Не терять');await expect(panel.locator('select option')).toHaveText(['Не терять']);
 await page.locator('.history-actions button').first().click();await expect(name).toHaveValue(initial);await expect(panel.locator('select option')).toHaveText(['Не терять']);await page.locator('.history-actions button').nth(1).click();await expect(name).toHaveValue('Изменённый риг');await expect(panel.locator('select option')).toHaveText(['Не терять']);
});

test('undo across new projects restores each project’s own assistant data',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('tab',{name:'Ассистент',exact:true}).click();const panel=page.locator('.assistant-panel');await panel.getByRole('button',{name:'Создать чат'}).click();await panel.getByLabel('Имя чата').fill('Исходный');await expect(panel.locator('select option')).toHaveText(['Исходный']);
 await page.getByRole('button',{name:'Создать',exact:true}).click();await expect(panel.locator('select option')).toHaveText(['Нет чатов']);await panel.getByRole('button',{name:'Создать чат'}).click();await panel.getByLabel('Имя чата').fill('Другой');await expect(panel.locator('select option')).toHaveText(['Другой']);
 await page.locator('.history-actions button').first().click();await expect(panel.locator('select option')).toHaveText(['Исходный']);await page.locator('.history-actions button').nth(1).click();await expect(panel.locator('select option')).toHaveText(['Другой']);
});

test('model address and port are application settings, never project data',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('tab',{name:'Ассистент',exact:true}).click();const panel=page.locator('.assistant-panel');await panel.getByRole('button',{name:'Подключение',exact:true}).click();
 await panel.getByLabel('Адрес сервера модели').fill('http://192.168.1.5');await panel.getByLabel('Порт сервера модели').fill('4567');await panel.getByLabel('Модель ассистента').fill('local-model');await panel.getByRole('button',{name:'Сохранить подключение'}).click();await expect(panel.getByRole('status')).toContainText('Соединение ещё не проверялось');
 await expect.poll(()=>page.evaluate(()=>JSON.parse(localStorage.getItem('yappy.editor-preferences.v1')??'{}').assistantConnection?.port)).toBe(4567);await expect.poll(()=>page.evaluate(()=>!!localStorage.getItem('yappytuberplus.preset.v2'))).toBe(true);expect(await page.evaluate(()=>localStorage.getItem('yappytuberplus.preset.v2'))).not.toContain('192.168.1.5');
 await page.reload();await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('tab',{name:'Ассистент',exact:true}).click();await panel.getByRole('button',{name:'Подключение',exact:true}).click();await expect(panel.getByLabel('Адрес сервера модели')).toHaveValue('http://192.168.1.5');await expect(panel.getByLabel('Порт сервера модели')).toHaveValue('4567');
 await panel.getByLabel('Адрес сервера модели').fill('http://user:password@host');await panel.getByRole('button',{name:'Сохранить подключение'}).click();await expect(panel.getByRole('status')).toContainText('без пути');expect(await page.evaluate(()=>JSON.parse(localStorage.getItem('yappy.editor-preferences.v1')!).assistantConnection.address)).toBe('http://192.168.1.5');
});

test('detached assistant changes only owner connection preferences',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);const tab=page.getByRole('tab',{name:'Ассистент',exact:true});await tab.click();await tab.click({button:'right'});const popup=page.waitForEvent('popup');await page.getByRole('button',{name:'Отделить: Ассистент',exact:true}).click();const child=await popup,panel=child.locator('.assistant-panel');await expect(panel).toBeVisible();await panel.getByRole('button',{name:'Подключение',exact:true}).click();await panel.getByLabel('Порт сервера модели').fill('4321');await panel.getByRole('button',{name:'Сохранить подключение'}).click();await expect(panel.getByRole('status')).toContainText('Настройки сохранены');await expect.poll(()=>page.evaluate(()=>JSON.parse(localStorage.getItem('yappy.editor-preferences.v1')??'{}').assistantConnection?.port)).toBe(4321);await child.getByRole('button',{name:'Вернуть в редактор'}).click();
});
