import {test,expect} from '@playwright/test';
test('settings persist independent file autosave, exit warning and animation preferences',async({page})=>{
 await page.goto('/');await page.getByRole('button',{name:'Параметры',exact:true}).click();let dialog=page.getByRole('dialog',{name:'Параметры приложения'});
 await expect(dialog.getByLabel('Автоматически сохранять файл',{exact:true})).toBeChecked();await expect(dialog.getByLabel('Интервал автосохранения')).toHaveValue('5');
 await dialog.getByLabel('Интервал автосохранения').selectOption('15');await dialog.getByLabel('Предупреждать о несохранённых изменениях при выходе').uncheck();
 await dialog.getByRole('tab',{name:'Анимации',exact:true}).click();await dialog.getByLabel('Анимации редактора',{exact:true}).uncheck();await expect(page.locator('html')).toHaveAttribute('data-editor-motion','off');
 await dialog.getByRole('button',{name:'Закрыть параметры'}).click();await page.reload();await page.getByRole('button',{name:'Параметры',exact:true}).click();dialog=page.getByRole('dialog',{name:'Параметры приложения'});await expect(dialog.getByLabel('Интервал автосохранения')).toHaveValue('15');await expect(dialog.getByLabel('Предупреждать о несохранённых изменениях при выходе')).not.toBeChecked();await expect(dialog.getByLabel('Автоматически сохранять файл',{exact:true})).toBeChecked();
});
