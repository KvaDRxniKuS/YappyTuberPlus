import {test,expect} from '@playwright/test';
import {startResourceGuard,RESOURCE_LIMIT,ResourceGuardError} from '../../src/engine/resourceGuard';
import {newVersionReport,runVersionCheck} from '../../src/engine/versionCheck';
test('guard detects overshoot and records failure rather than user cancellation',async()=>{
 const controller=new AbortController();let calls=0;const stop=startResourceGuard(controller,()=>{},async()=>({processes:[{privateBytes:++calls===1?100:RESOURCE_LIMIT+1}]} as any),true,5);
 await expect.poll(()=>controller.signal.aborted).toBe(true);expect(controller.signal.reason).toBeInstanceOf(ResourceGuardError);stop();
 const result=await runVersionCheck({report:newVersionReport({}),signal:controller.signal,context:()=>({engineStatus:'ready'}),checks:[],measure:async()=>'',stress:async()=>({restored:true}),observe:async()=>({status:'not-checked',text:''}),progress:()=>{},update:()=>{}});
 expect(result.status).toBe('failed');expect(result.results.find(r=>r.id==='resource-guard')?.evidence).toMatchObject({privateBytes:RESOURCE_LIMIT+1,measuredProcesses:1,totalProcesses:1,limitBytes:8*1024**3});
});
test('unavailable guard is disclosed and stopping suppresses late probe results',async()=>{
 const c=new AbortController(),warnings:string[]=[];startResourceGuard(c,w=>warnings.push(w),async()=>({} as any),false);expect(warnings).toHaveLength(1);
 let resolve!:(v:any)=>void;const pending=new Promise<any>(r=>resolve=r);const stop=startResourceGuard(c,w=>warnings.push(w),()=>pending,true,5);stop();resolve({processes:[{privateBytes:RESOURCE_LIMIT+1}]});await pending;await new Promise(r=>setTimeout(r,15));expect(c.signal.aborted).toBe(false);
});

test('partial private-memory coverage warns but still stops when measured processes exceed limit',async()=>{
 const controller=new AbortController(),warnings:string[]=[];const stop=startResourceGuard(controller,w=>warnings.push(w),async()=>({processes:[{privateBytes:RESOURCE_LIMIT+1},{privateBytes:null}]} as any),true,5);
 await expect.poll(()=>controller.signal.aborted).toBe(true);expect(warnings[0]).toContain('1/2');expect(controller.signal.reason).toMatchObject({measured:1,processes:2});stop();
});


test('guard allows exactly 8 GiB and stops only after it is exceeded',async()=>{
 expect(RESOURCE_LIMIT).toBe(8*1024**3);
 const controller=new AbortController();let bytes=RESOURCE_LIMIT;
 const stop=startResourceGuard(controller,()=>{},async()=>({processes:[{privateBytes:bytes}]} as any),true,5);
 await new Promise(r=>setTimeout(r,20));expect(controller.signal.aborted).toBe(false);
 bytes++;await expect.poll(()=>controller.signal.aborted).toBe(true);
 expect((controller.signal.reason as Error).message).toContain('8 ГиБ');stop();
});
