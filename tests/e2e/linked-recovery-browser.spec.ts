import {test,expect} from '@playwright/test';
test('recovery stays compact and survives closing, reload and cancelled deletion',async({page})=>{
 const data=[{panel:'p',callback:'edit',args:'important draft'}];
 await page.addInitScript(value=>{if(!localStorage.getItem('yappy.recovery.test-host'))localStorage.setItem('yappy.recovery.test-host',JSON.stringify(value));},data);
 await page.goto('/?linkedPanel=test-host&editorSession=test-session');
 const badge=page.getByLabel('Неподтверждённые правки: 1');
 await expect(badge).toBeVisible();await expect(page.getByLabel('Сохранённые черновики')).toHaveCount(0);
 await badge.click();const field=page.getByLabel('Сохранённые черновики');await expect(field).toHaveValue(JSON.stringify(data,null,2));
 await badge.click();await expect(field).toHaveCount(0);
 await page.reload();await expect(badge).toBeVisible();await badge.click();await expect(field).toContainText('important draft');
 page.once('dialog',dialog=>dialog.dismiss());await page.getByRole('button',{name:'Очистить после копирования'}).click();await expect(field).toBeVisible();
 expect(await page.evaluate(()=>localStorage.getItem('yappy.recovery.test-host'))).toBe(JSON.stringify(data));
 page.once('dialog',dialog=>dialog.accept());await page.getByRole('button',{name:'Очистить после копирования'}).click();await expect(badge).toHaveCount(0);
 expect(await page.evaluate(()=>localStorage.getItem('yappy.recovery.test-host'))).toBeNull();
});
