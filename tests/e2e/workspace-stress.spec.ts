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
