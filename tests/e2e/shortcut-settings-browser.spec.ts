import {test,expect} from '@playwright/test';
test('scene guide opens shared vertical Settings; tool keys rebind with conflict protection',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('button',{name:'Клавиши и сочетания',exact:true}).click();
 const dialog=page.getByRole('dialog',{name:'Параметры приложения'});await expect(dialog.getByRole('tab',{name:'Горячие клавиши',exact:true})).toHaveAttribute('aria-selected','true');await expect(dialog.getByRole('tablist',{name:'Настройки приложения'})).toHaveAttribute('aria-orientation','vertical');
 const field=dialog.getByLabel('Клавиша: База и топология артмеша',{exact:true});await field.focus();await page.keyboard.press('KeyV');await expect(dialog.getByRole('alert')).toContainText('занята');await page.keyboard.press('KeyQ');await expect(field).toHaveValue('Q');
 await page.keyboard.press('Escape');await expect(dialog).toHaveCount(0);await page.locator('.scene-viewport').focus();await page.keyboard.press('KeyQ');await expect(page.getByLabel('Редактор артмеша',{exact:true})).toBeVisible();
 expect(await page.evaluate(()=>JSON.parse(localStorage.getItem('yappy.tool-bindings.v1')!).deform)).toBe('KeyQ');
});
