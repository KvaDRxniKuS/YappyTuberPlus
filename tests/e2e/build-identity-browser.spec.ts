import {test,expect} from '@playwright/test';

test('status bar displays and copies commit and modified-source state',async({page})=>{
 await page.route('**/build.json',route=>route.fulfill({status:200,contentType:'application/json',body:JSON.stringify({version:'1.1.36.9.2.5.30',commit:'abc1234',dirty:true,builtAt:'2026-10-24T12:00:00Z'})}));
 await page.addInitScript(()=>Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:async(text:string)=>{(window as any).__copiedBuild=text;}}}));
 await page.goto('/');const status=page.locator('.status-version');await expect(status).toContainText('коммит abc1234');await expect(status).toContainText('есть изменения исходников');
 await status.click();await expect.poll(()=>page.evaluate(()=>(window as any).__copiedBuild)).toContain('коммит abc1234 · есть изменения исходников');
});

test('missing build passport is explicitly unknown rather than the checkout commit',async({page})=>{
 await page.route('**/build.json',route=>route.fulfill({status:404,body:''}));await page.goto('/');await expect(page.locator('.status-version')).toContainText('коммит неизвестен');
});
