import {test,expect} from '@playwright/test';
test('linked fixed panel selects its target through reusable tree picker',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 await page.locator('.tree-row').first().click({button:'right'});const popup=page.waitForEvent('popup');await page.getByRole('button',{name:'Скрипт объекта',exact:true}).click();const child=await popup;
 await expect(child.locator('.cm-content')).toBeVisible();const trigger=child.getByRole('button',{name:'Объект закреплённой панели',exact:true});await trigger.click();
 await child.getByLabel('Поиск: Объект закреплённой панели',{exact:true}).fill('Тело');await child.getByRole('treeitem',{name:'Тело',exact:true}).click();await expect(trigger).toContainText('Тело');
 await child.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();await expect(page.getByRole('button',{name:'Объект закреплённой панели',exact:true})).toContainText('Тело');
});
