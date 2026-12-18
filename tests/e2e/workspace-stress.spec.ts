import {test,expect} from '@playwright/test';
import {defaultWorkspace,type Workspace} from '../../src/engine/workspace';
import {runWorkspaceStress} from '../../src/workspace/workspaceStress';
for(const mode of ['success','cancel','guard','failure'] as const)test(`synthetic workspace stress restores original layout on ${mode}`,async()=>{
 const initial=defaultWorkspace(),original=structuredClone(initial),controller=new AbortController();let current:Workspace=initial,samples=0;
 const result=await runWorkspaceStress({initial,apply:w=>current=w,signal:controller.signal,flush:async()=>{},waitReady:async()=>{},progress:()=>{},measure:async()=>{
  samples++;if(samples===2&&mode==='cancel')controller.abort();if(samples===2&&mode==='failure')throw new Error('measurement failed');
  return JSON.stringify({native:{peakPrivateBytes:mode==='guard'?9*1024**3:1024}});
 }});
 expect(current).toEqual(original);expect(initial).toEqual(original);expect(result.restored).toBe(true);
 if(mode==='success'){expect(result.error).toBeNull();expect(result.results).toHaveLength(14);}else expect(result.cancelled||result.error!==null).toBe(true);
});

test('guard stop restores first and retains an after-close sample without hiding the failure',async()=>{
 const initial=defaultWorkspace(),controller=new AbortController();let current=initial,calls=0;const stages:string[]=[];
 const result=await runWorkspaceStress({initial,signal:controller.signal,apply:w=>{current=w;},flush:async()=>{},waitReady:async()=>{},progress:()=>{},measure:async stage=>{stages.push(stage);calls++;if(stage==='После закрытия тестовых окон')expect(current).toEqual(initial);return JSON.stringify({native:{peakPrivateBytes:calls===2?9*1024**3:1024}});}});
 expect(result.error).toContain('8 ГиБ');expect(stages).toEqual(['Редактор: исходный уровень','Одно дочернее окно','После закрытия тестовых окон']);expect(result.results.at(-1)?.stage).toBe('После закрытия тестовых окон');
});

test('post-close sample waits for window closure, timeout is reported and never mislabeled',async()=>{
 const initial=defaultWorkspace(),controller=new AbortController();let released!:()=>void;const closed=new Promise<void>(r=>released=r),stages:string[]=[];let observedHosts:string[]=[];
 const task=runWorkspaceStress({initial,signal:controller.signal,apply:()=>{},flush:async()=>{},waitReady:async()=>{},waitClosed:async hosts=>{observedHosts=hosts;await closed;},progress:()=>{},measure:async stage=>{stages.push(stage);return JSON.stringify({native:{peakPrivateBytes:stages.length===2?9*1024**3:1}});}});
 await expect.poll(()=>observedHosts.length).toBe(1);expect(stages).not.toContain('После закрытия тестовых окон');released();const result=await task;expect(result.closeConfirmed).toBe(true);expect(stages.at(-1)).toBe('После закрытия тестовых окон');
 const failed=await runWorkspaceStress({initial,signal:new AbortController().signal,apply:()=>{},flush:async()=>{},waitReady:async()=>{},waitClosed:async()=>{throw new Error('close timeout');},progress:()=>{},measure:async()=>JSON.stringify({native:{peakPrivateBytes:9*1024**3}})});
 expect(failed.closeConfirmed).toBe(false);expect(failed.closeError).toBe('close timeout');expect(failed.error).toContain('8 ГиБ');expect(failed.results.some(r=>r.stage==='После закрытия тестовых окон')).toBe(false);
});

test('continuous guard abort gets bounded post-close sample, user cancellation does not',async()=>{
 const {ResourceGuardError}=await import('../../src/engine/resourceGuard');const initial=defaultWorkspace();
 for(const mode of ['guard','cancel','close-timeout','cancel-recovery'] as const){
  const controller=new AbortController(),recovery=new AbortController(),stages:string[]=[];let closed=false;
  const result=await runWorkspaceStress({initial,signal:controller.signal,recoverySignal:recovery.signal,apply:()=>{},flush:async()=>{},waitReady:async()=>{},waitClosed:async()=>{if(mode==='close-timeout')throw new Error('timeout');closed=true;},progress:()=>{},measure:async(stage,signal)=>{
   stages.push(stage);if(stage==='Одно дочернее окно'){controller.abort(mode==='cancel'?undefined:new ResourceGuardError(9*1024**3,1,1));throw new DOMException('cancel','AbortError');}
   if(stage==='После закрытия тестовых окон'){expect(closed).toBe(true);expect(signal?.aborted).toBe(false);if(mode==='cancel-recovery'){recovery.abort();return await new Promise<string>((_,reject)=>signal!.addEventListener('abort',()=>reject(new Error('cancelled')),{once:true}));}}
   return JSON.stringify({native:{peakPrivateBytes:1}});
  }});
  expect(result.closeConfirmed).toBe(mode!=='close-timeout');expect(stages.includes('После закрытия тестовых окон')).toBe(mode==='guard'||mode==='cancel-recovery');
  expect(result.results.some(r=>r.stage==='После закрытия тестовых окон')).toBe(mode==='guard');if(mode==='cancel-recovery')expect(result.recoveryError).toContain('замер');
 }
});

test('between-measurement guard uses 8 GiB rather than the former 4 GiB threshold',async()=>{
 const initial=defaultWorkspace();
 const result=await runWorkspaceStress({initial,signal:new AbortController().signal,apply:()=>{},flush:async()=>{},waitReady:async()=>{},progress:()=>{},measure:async()=>JSON.stringify({native:{peakPrivateBytes:5*1024**3}})});
 expect(result.error).toBeNull();expect(result.results).toHaveLength(14);
});
