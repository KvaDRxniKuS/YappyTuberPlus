import {test,expect} from '@playwright/test';
test('linked fixed panel selects its target through reusable tree picker',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 await page.locator('.tree-row').first().click({button:'right'});const popup=page.waitForEvent('popup');await page.getByRole('button',{name:'Скрипт объекта',exact:true}).click();const child=await popup;
 await expect(child.locator('.cm-content')).toBeVisible();const trigger=child.getByRole('button',{name:'Объект закреплённой панели',exact:true});await trigger.click();
 await child.evaluate(()=>document.documentElement.style.setProperty('--editor-motion-dialog-duration','2000ms'));await child.getByLabel('Поиск: Объект закреплённой панели',{exact:true}).fill('Тело');await child.getByRole('treeitem',{name:'Тело',exact:true}).click();await expect(trigger).toContainText('Тело');await expect(child.getByRole('tree',{name:'Объект закреплённой панели'})).toHaveCount(0);await expect(child.locator('.object-picker-popup[aria-hidden=true]')).toHaveAttribute('inert','');await trigger.click();await expect(child.getByRole('tree',{name:'Объект закреплённой панели'})).toBeVisible();await expect(child.locator('.object-picker-popup[aria-hidden=true]')).toHaveCount(0);await trigger.click();
 await child.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();await expect(page.getByRole('button',{name:'Объект закреплённой панели',exact:true})).toContainText('Тело');
});
