import {test,expect} from '@playwright/test';
test('child reload retries a lost bootstrap layout without losing acknowledged text',async({page,context})=>{
 test.setTimeout(90000);
 // Drop exactly one initial layout AFTER reload. Subsequent messages and all edit
 // commands are untouched, reproducing a cached-but-never-received bootstrap.
 await context.addInitScript(()=>{
  if(!location.search.includes('linkedPanel='))return;
  const Original=BroadcastChannel;
  class LossyChannel extends Original {
   postMessage(message:any){
    if(message.type==='hello'&&sessionStorage.getItem('drop-bootstrap')){
     const key=message.needsSnapshot?'bootstrap-requests':'settled-hellos';
     sessionStorage.setItem(key,String(Number(sessionStorage.getItem(key)??0)+1));
    }
    super.postMessage(message);
   }
   set onmessage(handler:((event:MessageEvent)=>void)|null){super.onmessage=handler?event=>{
    if(event.data.type==='layout'&&sessionStorage.getItem('drop-bootstrap')==='yes'){
     sessionStorage.setItem('drop-bootstrap','dropped');return;
    }
    handler.call(this,event);
   }:null;}
  }
  window.BroadcastChannel=LossyChannel;
 });
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 await page.getByRole('tab',{name:/Скрипт объекта/}).click();
 const opened=page.waitForEvent('popup');await page.getByRole('tab',{name:/Скрипт объекта/}).click({button:'right'});
 await page.getByRole('button',{name:'Отделить: Скрипт объекта',exact:true}).click();const child=await opened;
 const editor=child.locator('.cm-content');await expect(editor).toBeVisible();
 await editor.fill('x = 37\ny = 19');await editor.press('Tab');
 await expect.poll(()=>page.evaluate(()=>JSON.parse(localStorage.getItem('yappytuberplus.preset.v2')??'{}').objects?.[0]?.script)).toContain('x = 37');
 await child.evaluate(()=>sessionStorage.setItem('drop-bootstrap','yes'));
 await child.reload({waitUntil:'domcontentloaded'});
 await expect.poll(()=>child.evaluate(()=>sessionStorage.getItem('drop-bootstrap'))).toBe('dropped');
 await expect(editor).toBeVisible();await expect(editor).toContainText('x = 37');
 await expect.poll(()=>child.evaluate(()=>Number(sessionStorage.getItem('settled-hellos')??0))).toBeGreaterThanOrEqual(2);
 const requests=await child.evaluate(()=>Number(sessionStorage.getItem('bootstrap-requests')??0));expect(requests).toBeGreaterThanOrEqual(2);
 await expect.poll(()=>child.evaluate(()=>Number(sessionStorage.getItem('settled-hellos')??0))).toBeGreaterThanOrEqual(3);
 expect(await child.evaluate(()=>Number(sessionStorage.getItem('bootstrap-requests')??0))).toBe(requests);
 await child.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();await page.bringToFront();
 await expect(page.locator('.cm-content')).toContainText('x = 37');
});
