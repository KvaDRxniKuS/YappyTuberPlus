import {test,expect} from '@playwright/test';
test('current-version diagnostic completes real window transfers, collects observations and restores the workspace',async({page})=>{
 test.setTimeout(360000);await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const tabs=await page.locator('.dock-workspace [role=tab]').allTextContents();
 await page.getByRole('button',{name:'Диагностика',exact:true}).click();page.once('dialog',d=>d.accept());await page.getByRole('button',{name:'Проверить текущую версию',exact:true}).click();
 const observation=page.getByRole('dialog',{name:'Визуальное наблюдение',exact:true});let previous='';
 for(let i=0;i<7;i++){
  await expect(observation).toBeVisible({timeout:90000});await expect.poll(()=>observation.locator('h3').innerText(),{timeout:90000}).not.toBe(previous);previous=await observation.locator('h3').innerText();
  await observation.getByLabel('Текст наблюдения',{exact:true}).fill(`Browser automation checkpoint ${i}: ${previous}. Physical tablet/DPI/files not checked.`);
  await observation.getByLabel('Результат наблюдения',{exact:true}).selectOption(i===6?'not-checked':'passed');
  await observation.getByRole('button',{name:'Сохранить наблюдение и продолжить',exact:true}).click();
 }
 const result=page.getByRole('dialog',{name:'Отчёт проверки версии',exact:true});await expect(result).toBeVisible({timeout:30000});
 const report=JSON.parse(await result.getByLabel('Полный отчёт проверки версии').inputValue());
 expect(report.status).toBe('incomplete');expect(report.results.filter((r:any)=>r.kind==='measurement')).toHaveLength(14);expect(report.results.filter((r:any)=>r.kind==='observation')).toHaveLength(7);
 expect(report.results.find((r:any)=>r.id==='windows').status).toBe('passed');expect(report.workspace.restored).toBe(true);expect(report.results.some((r:any)=>r.status==='failed')).toBe(false);
 await result.getByRole('button',{name:'Закрыть отчёт',exact:true}).click();await expect(page.locator('.dock-workspace [role=tab]')).toHaveText(tabs);
 await expect.poll(()=>page.context().pages().length).toBe(1);
});
