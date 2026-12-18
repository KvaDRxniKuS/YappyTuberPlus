import {test,expect} from '@playwright/test';

test('editor tabs, assistant sections and dialogs share the visual language without losing controls',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const tabs=['Поведение','Состояния','Параметры','Фигура','Входы','Модули','Скрипт объекта','Глобальные','Ассистент'];
 for(const name of tabs){
  const tab=page.getByRole('tab',{name,exact:true});await tab.click();await expect(tab).toHaveAttribute('aria-selected','true');
  const contrast=await tab.evaluate(el=>getComputedStyle(el).color);expect(contrast).not.toBe('rgba(0, 0, 0, 0)');
 }
 await page.getByRole('tab',{name:'Входы',exact:true}).click();
 const header=page.locator('.input-module-list .module-group-head').first();
 await expect.poll(()=>header.evaluate(el=>{const title=el.querySelector<HTMLElement>('.module-group-toggle')!,status=el.querySelector<HTMLElement>(':scope > small')!;return title.getBoundingClientRect().right<=status.getBoundingClientRect().left;})).toBe(true);
 await page.getByRole('tab',{name:'Ассистент',exact:true}).click();
 const panel=page.locator('.assistant-panel');await expect(panel).toBeVisible();await expect(panel.getByLabel('История чата')).toContainText('Создайте чат');
 for(const name of ['Чаты','Роадмап','Чейнджлог и журнал','Подключение']){
  const button=panel.getByRole('button',{name,exact:true});await button.click();await expect(button).toHaveAttribute('aria-pressed','true');
 }
 await expect(panel.getByLabel('Адрес сервера модели')).toBeVisible();
 const selected=await panel.getByRole('button',{name:'Подключение',exact:true}).evaluate(el=>getComputedStyle(el).backgroundColor);
 const indicator=await page.locator('.dock-active-shape').last().evaluate(el=>getComputedStyle(el).backgroundColor);expect(selected).toBe(indicator);
 await page.getByRole('button',{name:'Параметры',exact:true}).click();const settings=page.getByRole('dialog',{name:'Параметры приложения'});await expect(settings).toBeVisible();
 const background=await settings.evaluate(el=>getComputedStyle(el).backgroundColor);
 for(const name of ['Автосохранение','Анимации','Горячие клавиши']){await settings.getByRole('tab',{name,exact:true}).click();await expect(settings.getByRole('tab',{name,exact:true})).toHaveAttribute('aria-selected','true');}
 await settings.getByRole('button',{name:'Закрыть параметры'}).click();
 await page.getByRole('button',{name:'Диагностика',exact:true}).click();const diagnostic=page.getByRole('dialog',{name:'Диагностика производительности'});await expect(diagnostic).toBeVisible();
 expect(await diagnostic.evaluate(el=>getComputedStyle(el).backgroundColor)).toBe(background);
 await expect(diagnostic.getByRole('button',{name:'Начать замер'})).toBeVisible();
});
