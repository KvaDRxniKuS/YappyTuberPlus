import {test,expect} from '@playwright/test';
import {EditorCloseFlow,ExclusiveTask,saveEditorSnapshot,type EditorCloseDependencies} from '../../src/engine/editorFileFlow';
test('file writes serialize and acknowledge only the exact snapshot written, not edits made during IO',async()=>{
 let current={text:'old'},release!:()=>void,writes=0;const lock=new ExclusiveTask<unknown>();
 const run=()=>lock.run(()=>saveEditorSnapshot(async()=>{},()=>current,async()=>{writes++;await new Promise<void>(resolve=>release=resolve);return 'file';}));const first=run(),second=run();expect(first).toBe(second);await new Promise(resolve=>setTimeout(resolve,0));current={text:'new'};release();expect((await first as any).snapshot.text).toBe('old');expect(writes).toBe(1);
});
function fixture(){const calls:string[]=[],state={dirty:true,warn:true,fail:false};const deps:EditorCloseDependencies={flush:async()=>{calls.push('flush');if(state.fail)throw new Error('offline');},dirty:()=>state.dirty,warn:()=>state.warn,save:async()=>{calls.push('save');state.dirty=false;return true;},persistRecovery:()=>calls.push('recovery'),closeOutputs:async()=>{calls.push('outputs');},prompt:open=>calls.push(open?'prompt':'dismiss'),error:()=>calls.push('error')};const flow=new EditorCloseFlow(()=>deps);return {flow,state,calls,finish:()=>calls.push('exit')};}
test('dirty close can cancel or exit without modifying the file but always retains recovery',async()=>{
 const {flow,state,calls,finish}=fixture();await flow.request(finish);expect(calls).toEqual(['flush','prompt']);flow.cancel();expect(flow.pending).toBe(false);await flow.request(finish);await flow.accept(false);expect(calls).not.toContain('save');expect(calls.slice(-4)).toEqual(['recovery','outputs','dismiss','exit']);expect(state.dirty).toBe(true);
});
test('save and exit waits for successful file save; disabled warning still flushes and persists recovery',async()=>{
 const a=fixture();await a.flow.request(a.finish);await a.flow.accept(true);expect(a.calls.indexOf('save')).toBeLessThan(a.calls.indexOf('exit'));
 const b=fixture();b.state.warn=false;await b.flow.request(b.finish);expect(b.calls).not.toContain('prompt');expect(b.calls).toContain('recovery');expect(b.calls).toContain('exit');
 const c=fixture();c.state.fail=true;await c.flow.request(c.finish);expect(c.calls).not.toContain('exit');expect(c.calls).toContain('error');
});

test('late child edits after save cannot be discarded by Save and exit',async()=>{
 let dirty=true,flushes=0;const calls:string[]=[];
 const flow=new EditorCloseFlow(()=>({flush:async()=>{if(++flushes===2)dirty=true;},dirty:()=>dirty,warn:()=>true,save:async()=>{dirty=false;return true;},persistRecovery:()=>calls.push('recovery'),closeOutputs:async()=>{},prompt:()=>{},error:()=>calls.push('error')}));
 await flow.request(()=>calls.push('exit'));await flow.accept(true);expect(calls).toEqual(['error']);expect(flow.pending).toBe(true);
});

test('Save As queues behind a write instead of inheriting its result; subsequent Save runs after Save As',async()=>{
 const gate=new ExclusiveTask<string>(),calls:string[]=[];let release!:()=>void;
 const first=gate.run(async()=>{calls.push('auto');await new Promise<void>(resolve=>release=resolve);return 'old';},'save');
 const as=gate.run(async()=>{calls.push('as');return 'new';},'save-as');
 const last=gate.run(async()=>{calls.push('save-new');return 'new';},'save');
 expect(as).not.toBe(first);expect(last).not.toBe(first);expect(gate.busy).toBe(true);
 await Promise.resolve();release();await expect(as).resolves.toBe('new');await expect(last).resolves.toBe('new');await gate.idle();expect(calls).toEqual(['auto','as','save-new']);expect(gate.busy).toBe(false);
});
test('a rejected write does not poison queued saves or close waiting for idle',async()=>{
 const gate=new ExclusiveTask<string>();const failed=gate.run(async()=>{throw new Error('disk full');},'save');
 const succeeded=gate.run(async()=>'new-path','save-as');await expect(failed).rejects.toThrow('disk full');await gate.idle();await expect(succeeded).resolves.toBe('new-path');expect(gate.busy).toBe(false);
});
test('a previously clean project gets a warning when final flush discovers edits',async()=>{
 const a=fixture();a.state.dirty=false;let flushes=0;
 const flow=new EditorCloseFlow(()=>({flush:async()=>{if(++flushes===2)a.state.dirty=true;},dirty:()=>a.state.dirty,warn:()=>true,save:async()=>true,persistRecovery:()=>a.calls.push('recovery'),closeOutputs:async()=>{},prompt:()=>a.calls.push('prompt'),error:()=>a.calls.push('error')}));
 await flow.request(a.finish);expect(a.calls).toEqual(['prompt']);expect(flow.pending).toBe(true);flow.cancel();expect(a.calls).not.toContain('exit');
});
