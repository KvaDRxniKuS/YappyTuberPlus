import {test,expect} from '@playwright/test';
import {versionSelfChecks} from '../../src/engine/versionSelfChecks';
import {newVersionReport,runVersionCheck} from '../../src/engine/versionCheck';
for(const check of versionSelfChecks())test(`shipped self-check: ${check.id}`,async()=>{await check.run();});
for(const mode of ['success','cancel','failure','unavailable'] as const)test(`version report keeps detailed and partial results: ${mode}`,async()=>{
 const controller=new AbortController(),updates:unknown[]=[];const report=newVersionReport({build:{commit:'test'}});
 const result=await runVersionCheck({report,signal:controller.signal,context:()=>({engineStatus:'ready'}),checks:[{id:'fixture',title:'fixture',run:()=>({actual:4})}],measure:async()=>JSON.stringify({native:{status:mode==='unavailable'?'browser-unavailable':'measured'}}),update:r=>updates.push(r),progress:()=>{},observe:async()=>{if(mode==='cancel'){controller.abort();throw new DOMException('cancel','AbortError');}return {status:'passed',text:'No flicker, text retained'};},stress:async(_signal,measure,_progress,inspect)=>{await measure('baseline');if(mode==='failure')throw new Error('launch failed');await inspect?.('Два окна: scene');return {restored:true};}});
 expect(updates.length).toBeGreaterThan(4);expect(result.results.find(r=>r.id==='fixture')?.evidence).toEqual({actual:4});expect(result.finishedAt).toBeTruthy();
 expect(result.status).toBe(mode==='success'?'completed':mode==='cancel'?'cancelled':mode==='failure'?'failed':'incomplete');
 if(mode==='success')expect(result.results.filter(r=>r.kind==='observation').every(r=>r.observation==='No flicker, text retained')).toBe(true);
});

test('suggestions remain distinct from errors and unchecked results with priority preserved',async()=>{
 const run=async(status:'with-notes'|'failed'|'not-checked')=>runVersionCheck({report:newVersionReport({}),signal:new AbortController().signal,context:()=>({engineStatus:'ready'}),checks:[],measure:async()=>'',stress:async(_s,_m,_p,inspect)=>{await inspect?.('Два окна: scene');return {restored:true};},observe:async req=>({status:req.id==='native-input-files'?status:'with-notes',text:'Предложение по интерфейсу'}),progress:()=>{},update:()=>{}});
 const notes=await run('with-notes');expect(notes.status).toBe('completed-with-notes');expect(notes.summary?.['with-notes']).toBe(3);expect(notes.results.some(x=>x.observation==='Предложение по интерфейсу')).toBe(true);
 expect((await run('failed')).status).toBe('failed');expect((await run('not-checked')).status).toBe('incomplete');
});
