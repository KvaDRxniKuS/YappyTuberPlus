import {test,expect} from '@playwright/test';
test('linked frame view coalesces live updates, pauses while hidden and catches up on activation',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 await page.evaluate(async()=>{
  const rm=await import('/node_modules/.vite/deps/react.js'),React=rm.default??rm,dm=await import('/node_modules/.vite/deps/react-dom_client.js'),{createRoot}=dm.default??dm;
  const {StreamedLinkedFrame,setLinkedFrame}=await import('/src/workspace/linkedFrame.tsx'),{frameProduced}=await import('/src/engine/frameSignal.ts');const host=document.createElement('div');host.id='linked-frame-test';document.body.append(host);
  const panel=({frame}:any)=>React.createElement('span',{'data-testid':'linked-seq'},String(frame?.seq??'none'));
  const root=createRoot(host);(window as any).setLinkedVisible=(visible:boolean)=>root.render(React.createElement(StreamedLinkedFrame,{component:panel,componentProps:{active:visible}}));
  (window as any).pushLinkedFrame=(seq:number)=>{setLinkedFrame({seq} as any);frameProduced();};(window as any).setLinkedVisible(true);
 });
 await page.evaluate(()=>(window as any).pushLinkedFrame(1));await expect(page.getByTestId('linked-seq')).toHaveText('1');await page.evaluate(()=>{(window as any).pushLinkedFrame(2);(window as any).pushLinkedFrame(3);});await expect(page.getByTestId('linked-seq')).toHaveText('3');
 await page.evaluate(()=>(window as any).setLinkedVisible(false));await page.waitForTimeout(200);await page.evaluate(()=>(window as any).pushLinkedFrame(4));await page.waitForTimeout(200);await expect(page.getByTestId('linked-seq')).toHaveText('3');await page.evaluate(()=>(window as any).setLinkedVisible(true));await expect(page.getByTestId('linked-seq')).toHaveText('4');
});
test('detached script receives changing runtime frame without rebuilding its editor',async({page})=>{
 test.setTimeout(90000);await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);const tab=page.getByRole('tab',{name:/Скрипт объекта/});await tab.click();const popup=page.waitForEvent('popup');await tab.click({button:'right'});await page.getByRole('button',{name:'Отделить: Скрипт объекта',exact:true}).click();const child=await popup;const editor=child.locator('.cm-content');await expect(editor).toBeVisible();await editor.evaluate(el=>(el as HTMLElement).dataset.preserved='yes');
 const counter=child.locator('.runtime-heading small').last();await expect(counter).toContainText('#',{timeout:30000});const first=await counter.innerText();await expect.poll(()=>counter.innerText(),{timeout:15000}).not.toBe(first);await expect(editor).toHaveAttribute('data-preserved','yes');
 await child.getByRole('button',{name:'Вернуть в редактор',exact:true}).click();
});
