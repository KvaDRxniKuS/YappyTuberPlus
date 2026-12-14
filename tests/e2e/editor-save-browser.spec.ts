import {test,expect} from '@playwright/test';
import {readFile} from 'node:fs/promises';
import {createEmptyPreset} from '../../src/data/demoPreset';
import {makeShape} from '../../src/engine/preset';

test('owner file download flushes focused linked editor drafts into the actual saved snapshot',async({page})=>{
 const preset=createEmptyPreset('Flush save regression');preset.objects=[makeShape('surface','Surface',100,100,0,0)];
 await page.addInitScript(value=>{localStorage.setItem('yappytuberplus.preset.v2',JSON.stringify(value));localStorage.setItem('yappy.editor-preferences.v1',JSON.stringify({warnUnsaved:false}));},preset);
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(1);await page.locator('.tree-row').click();
 await page.getByRole('tab',{name:/Скрипт объекта/}).click();const popup=page.waitForEvent('popup');await page.getByRole('tab',{name:/Скрипт объекта/}).click({button:'right'});await page.getByRole('button',{name:'Отделить: Скрипт объекта',exact:true}).click();const child=await popup;
 const editor=child.locator('.cm-content');await expect(editor).toBeVisible();await editor.click();await child.keyboard.press('Control+End');await child.keyboard.insertText('\n// child_unblurred_file_snapshot');
 // Dispatch Save while the child still owns focus, before the normal draft debounce.
 const download=page.waitForEvent('download');await page.getByRole('button',{name:'Сохранить',exact:true}).dispatchEvent('click');
 const file=await download,path=await file.path();expect(path).not.toBeNull();const saved=JSON.parse(await readFile(path!,'utf8'));
 expect(saved.objects[0].script).toContain('child_unblurred_file_snapshot');
 await expect(editor).toContainText('child_unblurred_file_snapshot');
 expect(saved.name).toBe('Flush save regression');
});
