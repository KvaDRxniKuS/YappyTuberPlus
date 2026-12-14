import {test,expect} from '@playwright/test';
import {idempotentWindowClose} from '../../src/workspace/windowLifecycle';
test('owner cleanup tolerates a child already closed by the OS',async()=>{
 const close=idempotentWindowClose(async()=>{throw new Error('window not found');},async()=>false);
 await expect(close()).resolves.toBeUndefined();await expect(close()).resolves.toBeUndefined();
});
test('concurrent destroy requests share one operation and errors on a live window remain visible',async()=>{
 let calls=0,done!:()=>void;const close=idempotentWindowClose(()=>{calls++;return new Promise<void>(resolve=>done=resolve);},async()=>true);
 const a=close(),b=close();expect(a).toBe(b);done();await a;await close();expect(calls).toBe(1);
 const fail=idempotentWindowClose(async()=>{throw new Error('permission denied');},async()=>true);
 await expect(fail()).rejects.toThrow('permission denied');await expect(fail()).rejects.toThrow('permission denied');
});
