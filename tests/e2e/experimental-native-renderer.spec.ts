import {test,expect} from '@playwright/test';
import {ExperimentalNativeRenderer,type ExperimentalNativeDevice} from '../../src/engine/experimentalNativeRenderer';
function deferred<T>(){let resolve!:(value:T)=>void,reject!:(reason?:unknown)=>void;const promise=new Promise<T>((yes,no)=>{resolve=yes;reject=no;});return {promise,resolve,reject};}
function device(){const loss=deferred<unknown>();const calls:number[]=[];let disposed=0,fail=false;const value:ExperimentalNativeDevice<number>={lost:loss.promise,render(frame){if(fail)throw Error('submit');calls.push(frame);},dispose(){disposed++;}};return {value,loss,calls,get disposed(){return disposed;},fail(){fail=true;}};}
test('fallback stays live during startup and handles failed init or submit',async()=>{
 const frames:number[]=[];const renderer=new ExperimentalNativeRenderer<number>(frame=>frames.push(frame));const init=deferred<ExperimentalNativeDevice<number>>();
 const starting=renderer.start(()=>init.promise);expect(renderer.mode).toBe('starting');renderer.render(1);expect(frames).toEqual([1]);
 init.reject(Error('unavailable'));expect(await starting).toBe(false);expect(renderer.mode).toBe('fallback');renderer.render(2);
 const gpu=device();expect(await renderer.start(async()=>gpu.value)).toBe(true);renderer.render(3);expect(gpu.calls).toEqual([3]);gpu.fail();renderer.render(4);
 expect(frames).toEqual([1,2,4]);expect(renderer.mode).toBe('fallback');expect(gpu.disposed).toBe(1);renderer.close();expect(()=>renderer.render(5)).toThrow(/closed/);
});
test('loss falls back and stale loss cannot retire a replacement',async()=>{
 const frames:number[]=[];const renderer=new ExperimentalNativeRenderer<number>(x=>frames.push(x));const first=device(),second=device();
 await renderer.start(async()=>first.value);await renderer.start(async()=>second.value);expect(first.disposed).toBe(1);
 first.loss.resolve('late');await Promise.resolve();expect(renderer.mode).toBe('native');renderer.render(1);expect(second.calls).toEqual([1]);
 second.loss.reject(Error('lost'));await Promise.resolve();expect(renderer.mode).toBe('fallback');expect(second.disposed).toBe(1);renderer.render(2);expect(frames).toEqual([2]);
});
test('cancelled or superseded factory never installs its late device',async()=>{
 const renderer=new ExperimentalNativeRenderer<number>(()=>{});const pending=deferred<ExperimentalNativeDevice<number>>(),old=device(),next=device();
 const start=renderer.start(()=>pending.promise);expect(await renderer.start(async()=>next.value)).toBe(true);pending.resolve(old.value);expect(await start).toBe(false);expect(old.disposed).toBe(1);old.loss.reject(Error('late discarded device'));await Promise.resolve();expect(renderer.mode).toBe('native');
 const late=deferred<ExperimentalNativeDevice<number>>(),lateDevice=device();const startLate=renderer.start(()=>late.promise);renderer.close();late.resolve(lateDevice.value);expect(await startLate).toBe(false);expect(lateDevice.disposed).toBe(1);expect(next.disposed).toBe(1);expect(renderer.mode).toBe('closed');expect(await renderer.start(async()=>device().value)).toBe(false);
});
