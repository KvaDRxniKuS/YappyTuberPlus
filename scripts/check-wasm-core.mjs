// Validate the artifact itself, not a filename or build stamp. This also runs
// when Cargo is unavailable, so npm build cannot silently ship an older core.
import {readFileSync} from "node:fs";
const expected=Number(/CORE_GENERATION:\s*u32\s*=\s*(\d+)/.exec(readFileSync(new URL("../crates/rig-core/src/lib.rs",import.meta.url),"utf8"))?.[1]);
try{
 const {instance}=await WebAssembly.instantiate(readFileSync(new URL("../public/rig_core.wasm",import.meta.url)),{});
 const {rig_alloc,rig_free,rig_call,memory}=instance.exports;
 const call=request=>{
  const data=new TextEncoder().encode(JSON.stringify(request)),pointer=rig_alloc(data.length);
  new Uint8Array(memory.buffer,pointer,data.length).set(data);
  const packed=rig_call(pointer,data.length);rig_free(pointer,data.length);
  const out=Number(packed&0xffffffffn),length=Number(packed>>32n);
  const text=new TextDecoder().decode(new Uint8Array(memory.buffer,out,length));rig_free(out,length);return JSON.parse(text);
 };
 const version=call({op:"version"});
 if(!Number.isFinite(expected)||!version.ok||version.core!==expected)throw new Error(`WASM core ${version.core??"unknown"}, требуется ${expected}. Пересоберите Rust/WASM, старый артефакт использовать нельзя.`);
 const created=call({op:"create",config:{canvas:{width:100,height:100},globals:"",objects:[{id:"probe",kind:"sprite",width:100,height:100,script:"states_art_w0_0 = mouse.x * 2",watch:["states_art_w0_0"]}]}});
 if(!created.ok)throw new Error("WASM vertex-only probe: create failed");
 const tick=call({op:"tick",handle:created.handle,now:.016,inputs:{values:{"mouse.x":.25},signals:{}},paused:false,resetClock:true});
 if(!tick.ok||tick.frame?.vars?.probe?.states_art_w0_0!==.5)throw new Error("WASM не вычисляет watched vertex-only weights");
 const regression=call({op:"create",config:{canvas:{width:100,height:100},globals:"",objects:[
  {id:"logic",kind:"sprite",width:100,height:100,script:"x = 1 && 0 || 1"},
  {id:"label",kind:"text",width:100,height:100,script:"text = twitch.chat.message(-5)"},
 ]}});
 if(!regression.ok)throw new Error("WASM regression probe: create failed");
 const checked=call({op:"tick",handle:regression.handle,now:0,inputs:{values:{},signals:{}},paused:false,resetClock:true});
 if(!checked.ok||checked.frame?.objects?.logic?.x!==1||(checked.frame?.texts?.label??"")!==""||checked.frame?.diagnostics?.length)
  throw new Error("WASM не поддерживает &&/|| или пустую историю чата");
 // Regression for the former fixed object-count limit. This fixture size is a
 // test point, never an application limit or a benchmark of large models.
 const manyObjects=Array.from({length:1300},(_,i)=>({id:`wasm_object_${i}`,kind:"sprite",width:1,height:1,script:i===1299?"x = 42":""}));
 const many=call({op:"create",config:{canvas:{width:100,height:100},globals:"",objects:manyObjects}});
 if(!many.ok)throw new Error("WASM не создаёт тестовую сцену из 1300 объектов");
 const manyFrame=call({op:"tick",handle:many.handle,now:0,inputs:{values:{},signals:{}},paused:false,resetClock:true});
 if(!manyFrame.ok||Object.keys(manyFrame.frame?.objects??{}).length!==manyObjects.length||manyFrame.frame?.objects?.wasm_object_1299?.x!==42||manyFrame.frame?.diagnostics?.length)
  throw new Error("WASM неправильно рассчитывает сцену из 1300 объектов");
 console.log(`WASM core ${expected}: версия, watch, логика, пустой чат и сцена из 1300 объектов проверены`);
}catch(error){console.error(error instanceof Error?error.message:String(error));process.exit(1);}
