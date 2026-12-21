import {test,expect,type Page} from '@playwright/test';

async function mount(page:Page){
 await page.goto('/');
 await page.evaluate(async()=>{
  const reactUrl='/node_modules/.vite/deps/react.js',domUrl='/node_modules/.vite/deps/react-dom_client.js',moduleUrl='/src/components/ModulesPanel.tsx',presetUrl='/src/engine/preset.ts';
  const {default:React}=await import(/* @vite-ignore */ reactUrl),{default:{createRoot}}=await import(/* @vite-ignore */ domUrl),{ModulesPanel}=await import(/* @vite-ignore */ moduleUrl),{normalizeModules}=await import(/* @vite-ignore */ presetUrl);
  const host=document.createElement('div');host.id='column-test-host';host.style.cssText='position:fixed;z-index:99999;left:0;top:0;width:1200px;height:850px;background:#161a20;display:flex;';document.body.append(host);
  const saved=JSON.parse(localStorage.getItem('test.manual.module.columns')??'null');const initial=saved?normalizeModules(saved):['a','b','c'].map(name=>({name,type:'manual',source:'manual',enabled:true,config:{mode:'number',min:0,max:1,step:.01}}));
  function App(){const [modules,setModules]=React.useState(initial);return React.createElement(ModulesPanel,{modules,devices:[],error:null,calibrate:async()=>null,cancelCalibration:()=>{},onChange:(next:unknown)=>{localStorage.setItem('test.manual.module.columns',JSON.stringify(next));setModules(next);}});}
  createRoot(host).render(React.createElement(App));
 });
 await expect(page.locator('#column-test-host [data-module-card]')).toHaveCount(3);
}
const card=(page:Page,name:string)=>page.locator(`#column-test-host [data-module-name="${name}"]`);
async function drop(page:Page,source:string,target:string,side:'left'|'right'|'center'){
 const box=await card(page,target).boundingBox();if(!box)throw Error('missing target');
 await card(page,source).locator('.order-handle:visible').dragTo(card(page,target),{targetPosition:{x:side==='left'?3:side==='right'?box.width-3:box.width/2,y:Math.min(box.height-3,15)}});
}

test('manual module columns survive resize, narrow warning, regrouping and reload',async({page})=>{
 await page.setViewportSize({width:1400,height:950});await mount(page);
 const root=page.locator('#column-test-host');
 await expect(root.locator('[data-module-column]')).toHaveCount(1);
 await expect(root.locator('[data-module-column="0"] [data-module-card]')).toHaveCount(3);
 const a=await card(page,'a').boundingBox(),b=await card(page,'b').boundingBox();expect(a&&b&&Math.abs(a.width-b.width)<1).toBeTruthy();expect(a!.width).toBeGreaterThan(1000);
 await drop(page,'b','a','right');await expect(root.locator('[data-module-column]')).toHaveCount(2);
 await expect(card(page,'a')).toHaveAttribute('data-too-narrow','false');await expect(card(page,'b')).toHaveAttribute('data-too-narrow','false');
 await drop(page,'c','b','right');await expect(root.locator('[data-module-column]')).toHaveCount(3);
 // Width change does not sort, merge or reject the chosen columns; contents
 // remain mounted so an unfinished input draft survives the warning.
 const draft=card(page,'a').locator('.module-name');await draft.fill('draft');
 await root.evaluate(el=>{(el as HTMLElement).style.width='520px';});
 await expect(root.locator('.module-too-narrow')).toHaveCount(3);await expect(root.locator('[data-module-column]')).toHaveCount(3);
 await root.evaluate(el=>{(el as HTMLElement).style.width='1200px';});
 await expect(root.locator('.module-too-narrow')).toHaveCount(0);await expect(draft).toHaveValue('draft');
 // Do not commit the intentionally unfinished name when dragging a different
 // card: put it back without blur.
 await draft.fill('a');
 await root.evaluate(el=>{(el as HTMLElement).style.width='520px';});await expect(root.locator('.module-too-narrow')).toHaveCount(3);
 await drop(page,'c','b','center');await expect(root.locator('[data-module-column]')).toHaveCount(2);
 await root.evaluate(el=>{(el as HTMLElement).style.width='1200px';});await expect(root.locator('.module-too-narrow')).toHaveCount(0);
 await expect(root.locator('[data-module-column="1"] [data-module-card]')).toHaveCount(2);
 await mount(page);await expect(root.locator('[data-module-column]')).toHaveCount(2);
 await expect(root.locator('[data-module-column="1"] [data-module-card]')).toHaveCount(2);
});
