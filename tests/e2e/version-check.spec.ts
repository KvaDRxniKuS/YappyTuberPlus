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
