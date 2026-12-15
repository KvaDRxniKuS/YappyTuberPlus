import {test,expect} from '@playwright/test';
import {defaultWorkspace,type Workspace} from '../../src/engine/workspace';
import {runWorkspaceStress} from '../../src/workspace/workspaceStress';
for(const mode of ['success','cancel','guard','failure'] as const)test(`synthetic workspace stress restores original layout on ${mode}`,async()=>{
 const initial=defaultWorkspace(),original=structuredClone(initial),controller=new AbortController();let current:Workspace=initial,samples=0;
 const result=await runWorkspaceStress({initial,apply:w=>current=w,signal:controller.signal,flush:async()=>{},waitReady:async()=>{},progress:()=>{},measure:async()=>{
  samples++;if(samples===2&&mode==='cancel')controller.abort();if(samples===2&&mode==='failure')throw new Error('measurement failed');
  return JSON.stringify({native:{peakPrivateBytes:mode==='guard'?5*1024**3:1024}});
 }});
 expect(current).toEqual(original);expect(initial).toEqual(original);expect(result.restored).toBe(true);
 if(mode==='success'){expect(result.error).toBeNull();expect(result.results).toHaveLength(14);}else expect(result.cancelled||result.error!==null).toBe(true);
});

test('guard stop restores first and retains an after-close sample without hiding the failure',async()=>{
 const initial=defaultWorkspace(),controller=new AbortController();let current=initial,calls=0;const stages:string[]=[];
 const result=await runWorkspaceStress({initial,signal:controller.signal,apply:w=>{current=w;},flush:async()=>{},waitReady:async()=>{},progress:()=>{},measure:async stage=>{stages.push(stage);calls++;if(stage==='После закрытия тестовых окон')expect(current).toEqual(initial);return JSON.stringify({native:{peakPrivateBytes:calls===2?5*1024**3:1024}});}});
 expect(result.error).toContain('4 ГиБ');expect(stages).toEqual(['Редактор: исходный уровень','Одно дочернее окно','После закрытия тестовых окон']);expect(result.results.at(-1)?.stage).toBe('После закрытия тестовых окон');
});
