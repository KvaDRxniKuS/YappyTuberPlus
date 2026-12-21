import {test,expect} from '@playwright/test';

test('browser WASM evaluates 1300 objects without a fixed project object limit',async({page})=>{
 await page.goto('/');
 const result=await page.evaluate(async()=>{
  const response=await fetch('/rig_core.wasm');if(!response.ok)throw new Error(`WASM HTTP ${response.status}`);
  const {instance}=await WebAssembly.instantiate(await response.arrayBuffer(),{});
  const {rig_alloc,rig_free,rig_call,memory}=instance.exports as unknown as {
   rig_alloc:(size:number)=>number;rig_free:(ptr:number,size:number)=>void;
   rig_call:(ptr:number,size:number)=>bigint;memory:WebAssembly.Memory;
  };
  const call=(request:unknown):any=>{
   const data=new TextEncoder().encode(JSON.stringify(request)),pointer=rig_alloc(data.length);
   new Uint8Array(memory.buffer,pointer,data.length).set(data);
   const packed=rig_call(pointer,data.length);rig_free(pointer,data.length);
   const out=Number(packed&0xffffffffn),length=Number(packed>>32n);
   const text=new TextDecoder().decode(new Uint8Array(memory.buffer,out,length));rig_free(out,length);return JSON.parse(text);
  };
  // 1300 is a regression fixture size, not a project limit or perf target.
  const objects=Array.from({length:1300},(_,i)=>({id:`o${i}`,kind:'sprite',width:1,height:1,script:i===1299?'x = 42':''}));
  const created=call({op:'create',config:{canvas:{width:100,height:100},globals:'',objects}});
  if(!created.ok)throw new Error(`create: ${JSON.stringify(created)}`);
  const tick=call({op:'tick',handle:created.handle,now:0,inputs:{values:{},signals:{}},paused:false,resetClock:true});
  return {ok:tick.ok,count:Object.keys(tick.frame?.objects??{}).length,last:tick.frame?.objects?.o1299?.x,diagnostics:tick.frame?.diagnostics};
 });
 expect(result).toEqual({ok:true,count:1300,last:42,diagnostics:[]});
});
