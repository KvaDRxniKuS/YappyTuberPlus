import {test,expect} from '@playwright/test';
test('version check replaces window test, cancels safely and retains a partial report across reload',async({page})=>{
 test.setTimeout(60000);await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 await page.getByRole('button',{name:'Диагностика',exact:true}).click();
 await expect(page.getByRole('button',{name:'Запустить тест окон',exact:true})).toHaveCount(0);
 page.once('dialog',d=>d.accept());await page.getByRole('button',{name:'Проверить текущую версию',exact:true}).click();
 await expect(page.getByLabel('Ход проверки версии')).toBeVisible();
 await page.getByRole('button',{name:'Остановить проверку версии',exact:true}).click();
 const report=page.getByRole('dialog',{name:'Отчёт проверки версии',exact:true});await expect(report).toBeVisible();
 const saved=await page.evaluate(()=>JSON.parse(localStorage.getItem('yappy.version-check.last.v1')!));expect(saved.status).toBe('cancelled');expect(saved.version).toBeTruthy();expect(saved.context.build).toBeTruthy();
 await page.reload();await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('button',{name:'Диагностика',exact:true}).click();await page.getByRole('button',{name:'Открыть отчёт проверки',exact:true}).click();await expect(report).toContainText('Отменено');
});
test('visual observations are saved while typing and included in downloadable JSON; interrupted draft is retained',async({page})=>{
 test.setTimeout(60000);await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 // Exercise the actual UI hook with a local no-window stress adapter. Engine
 // fixture checks remain real; no production timing or project data is changed.
 await page.evaluate(async()=>{
  const reactModule=await import('/node_modules/.vite/deps/react.js');const React=reactModule.default??reactModule;const rootModule=await import('/node_modules/.vite/deps/react-dom_client.js');const {createRoot}=rootModule.default??rootModule;const {useVersionCheck}=await import('/src/components/useVersionCheck.tsx');
  const host=document.createElement('div');document.body.append(host);
  function Harness(){const suite=useVersionCheck({context:()=>({engineStatus:'ready',build:{commit:'browser-fixture'}}),busy:false,hide:()=>{},stress:async(_s,_m,_p,inspect)=>{await inspect?.('Два окна: scene');return {restored:true};}});return React.createElement(React.Fragment,null,suite.section,suite.overlay);}
  createRoot(host).render(React.createElement(Harness));
 });
 page.once('dialog',d=>d.accept());await page.getByRole('button',{name:'Проверить текущую версию',exact:true}).click();
 const observation=page.getByRole('dialog',{name:'Визуальное наблюдение',exact:true});await expect(observation).toBeVisible();
 await page.getByLabel('Текст наблюдения',{exact:true}).fill('Второе окно: мерцание при смене панели');
 expect(await page.evaluate(()=>JSON.parse(localStorage.getItem('yappy.version-check.last.v1')!).results.some((r:any)=>r.observation==='Второе окно: мерцание при смене панели'))).toBe(true);
 await page.getByLabel('Результат наблюдения',{exact:true}).selectOption('failed');await page.getByRole('button',{name:'Сохранить наблюдение и продолжить'}).click();
 await expect(observation).toContainText('Раскладка после проверки');await page.getByLabel('Текст наблюдения',{exact:true}).fill('Черновик до отмены');await observation.getByRole('button',{name:'Остановить проверку версии',exact:true}).click();
 const result=page.getByRole('dialog',{name:'Отчёт проверки версии',exact:true});await expect(result).toBeVisible();
 const report=JSON.parse(await result.getByLabel('Полный отчёт проверки версии').inputValue());expect(report.results.some((r:any)=>r.status==='failed'&&r.observation.includes('мерцание'))).toBe(true);expect(report.results.some((r:any)=>r.observation==='Черновик до отмены')).toBe(true);
 const downloaded=page.waitForEvent('download');await result.getByRole('button',{name:'Скачать отчёт проверки',exact:true}).click();expect((await downloaded).suggestedFilename()).toContain('yappytuber-check-');
 await page.evaluate(()=>{const key='yappy.version-check.last.v1',saved=JSON.parse(localStorage.getItem(key)!);saved.status='running';saved.results.at(-1).status='running';localStorage.setItem(key,JSON.stringify(saved));});
 await page.reload();await expect(page.locator('.tree-row')).toHaveCount(10);await page.getByRole('button',{name:'Диагностика',exact:true}).click();await page.getByRole('button',{name:'Открыть отчёт проверки',exact:true}).click();
 const recovered=page.getByRole('dialog',{name:'Отчёт проверки версии',exact:true});await expect(recovered).toContainText('Прервано перезапуском');await expect(recovered).toContainText('Черновик до отмены');
});
test('owner restart restores the layout backup before opening synthetic windows',async({page})=>{
 await page.addInitScript(()=>{const normal=localStorage.getItem('yappytuberplus.workspace.v1');if(normal&&!sessionStorage.getItem('seeded-recovery')){localStorage.setItem('yappy.workspace-test.backup.v1',JSON.stringify({schema:1,workspace:JSON.parse(normal)}));localStorage.setItem('yappytuberplus.workspace.v1',JSON.stringify({version:1,root:null,panels:[],detached:{}}));sessionStorage.setItem('seeded-recovery','yes');}});
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);await page.reload();await expect(page.locator('.tree-row')).toHaveCount(10);expect(await page.evaluate(()=>localStorage.getItem('yappy.workspace-test.backup.v1'))).toBeNull();
});
