import {instanceInputs} from "../modules/values";
import {inputRange} from "../modules/registry";
import {useEffect,useState,useId} from "react";
import type {ModuleConfig,ModuleInstance} from "../types";
import {newPhysicsChain,newPhysicsNode,physicsChains,physicsPreview,physicsTest,type PhysicsChain,type PhysicsNode,type PhysicsSource} from "../modules/physics";
const nameOf=(s:string)=>s.replace(/[^A-Za-z0-9_]/g,"");
export function PhysicsEditor({module,modules,onConfig}:{module:ModuleInstance;modules:ModuleInstance[];onConfig:(config:ModuleConfig,label:string)=>void}){
 const listId=useId();
 const parameters=modules.filter(m=>m.type!=="physics").flatMap(m=>instanceInputs(m).map(spec=>({name:`${m.name}.${spec.name}`,...inputRange(m,spec)})));
 const chains=physicsChains(module),[selected,setSelected]=useState(0),[,refresh]=useState(0),[testing,setTesting]=useState(false);
 const chain=chains[selected],key=`${module.name}.${chain?.name}`;
 useEffect(()=>{const timer=setInterval(()=>refresh(n=>n+1),50);return()=>clearInterval(timer);},[]);
 useEffect(()=>{setTesting(false);return()=>{physicsTest.delete(key);};},[key]);
 const save=(next:PhysicsChain[])=>onConfig({...module.config,chains:next},"Настройка физики");
 const patch=(next:Partial<PhysicsChain>)=>save(chains.map((c,i)=>i===selected?{...c,...next}:c));
 const node=(index:number,next:Partial<PhysicsNode>)=>patch({nodes:chain.nodes.map((n,i)=>i===index?{...n,...next}:n)});
 const number=(label:string,value:number,change:(n:number)=>void,min?:number,max?:number)=><label>{label}<input type="number" step="any" min={min} max={max} value={value} onChange={e=>{const n=Number(e.target.value);if(Number.isFinite(n))change(Math.max(min??-1e6,Math.min(max??1e6,n)));}}/></label>;
 const space=(label:string,value:string,change:(s:"parent"|"world")=>void)=><label>{label}<select value={value} onChange={e=>change(e.target.value as "parent"|"world")}><option value="parent">Родитель</option><option value="world">Мир</option></select></label>;
 const pose=physicsPreview.get(key),test=physicsTest.get(key)??{x:0,y:0,rotation:0};
 return <div className="physics-editor"><datalist id={listId}>{parameters.map(p=><option key={p.name} value={p.name}/>)}</datalist>
  <p>Ось покоя 0° направлена вниз, +90° вправо. Выход узла: <code>{module.name}.{chain?.name??"цепочка"}.имя</code>. Для MVP используйте буквенные имена.</p>
  <div className="physics-actions"><select aria-label="Цепочка физики" value={selected} onChange={e=>setSelected(Number(e.target.value))}>{chains.map((c,i)=><option key={i} value={i}>{c.name}</option>)}</select><button onClick={()=>{let name="chain";let i=1;while(chains.some(c=>c.name===name))name=`chain_${i++}`;save([...chains,newPhysicsChain(name)]);setSelected(chains.length);}}>+ Цепочка</button>{chain&&<button onClick={()=>{save(chains.filter((_,i)=>i!==selected));setSelected(Math.max(0,selected-1));}}>Удалить цепочку</button>}</div>
  {chain&&<>
   <label>Имя цепочки<input value={chain.name} onChange={e=>{const name=nameOf(e.target.value);if(name&&!chains.some((c,i)=>i!==selected&&c.name===name))patch({name});}}/></label>
   <svg viewBox="-250 -50 500 450" className="physics-preview" aria-label="Предпросмотр общей симуляции" onPointerDown={e=>{if(testing)e.currentTarget.setPointerCapture(e.pointerId);}} onPointerMove={e=>{if(!testing||!e.buttons)return;const rect=e.currentTarget.getBoundingClientRect();physicsTest.set(key,{...test,x:(e.clientX-rect.left)/rect.width*500-250,y:(e.clientY-rect.top)/rect.height*450-50});}}>
    <path d="M -12 0 H 12 M 0 -12 V 12" stroke="#687d8c"/>
    {pose&&<><polyline points={pose.map(p=>`${p.x},${p.y}`).join(" ")} fill="none" stroke="#82d5c1" strokeWidth="2"/>{pose.map((p,i)=><g key={i}><circle cx={p.x} cy={p.y} r={i?5:8} fill={i?"#dcebf3":"#ffcd7a"}/><text x={p.x+9} y={p.y} fill="#cddfe8" fontSize="11">{i?`${chain.nodes[i-1]?.name}: ${p.value.toFixed(2)}`:"основание"}</text></g>)}</>}
   </svg>
   <label><input type="checkbox" checked={testing} onChange={e=>{setTesting(e.target.checked);if(e.target.checked)physicsTest.set(key,{x:0,y:0,rotation:0});else physicsTest.delete(key);}}/>Тестовый ввод (подменяет X/Y/поворот этой цепочки)</label>
   {testing&&number("Тестовый поворот, °",test.rotation,rotation=>{physicsTest.set(key,{...test,rotation});refresh(n=>n+1);})}
   <small>Перетаскивайте основание в предпросмотре. Симуляция работает только при общем запуске; пауза/стоп — общие кнопки приложения.</small>
   {(["x","y","rotation"] as const).map(axis=><fieldset key={axis}><legend>{axis==="rotation"?"Вращение":`Смещение ${axis.toUpperCase()}`}</legend>
    {number("Масштаб воздействия",chain[axis==="x"?"gainX":axis==="y"?"gainY":"gainRotation"],n=>patch({[axis==="x"?"gainX":axis==="y"?"gainY":"gainRotation"]:n}))}
    {chain[axis].map((s,i)=>{const update=(p:Partial<PhysicsSource>)=>patch({[axis]:chain[axis].map((v,j)=>j===i?{...v,...p}:v)});return <div className="physics-source" key={i}>
     <label>Параметр<input list={listId} placeholder="mouse.x / имя переменной" value={s.param} onChange={e=>{const param=e.target.value,meta=parameters.find(p=>p.name===param);update({param,...(meta?{min:meta.min,max:meta.max}:{})});}}/></label>
     {number("Min",s.min,n=>update({min:n}))}{number("Max",s.max,n=>update({max:n}))}{number("Вес",s.weight,n=>update({weight:n}))}
     <select aria-label="Смешивание источника" value={s.mode} onChange={e=>update({mode:e.target.value as PhysicsSource["mode"]})}><option value="sum">Сумма</option><option value="average">Нормализованный</option></select>
     <label><input type="checkbox" checked={s.invert} onChange={e=>update({invert:e.target.checked})}/>Инверсия</label><button onClick={()=>patch({[axis]:chain[axis].filter((_,j)=>j!==i)})}>Убрать вход</button>
    </div>;})}
    <button onClick={()=>patch({[axis]:[...chain[axis],{param:"",min:-1,max:1,invert:false,weight:1,mode:"sum"}]})}>+ Источник</button>
   </fieldset>)}
   {chain.nodes.map((n,i)=><fieldset key={i}><legend>Узел {i+1}: {n.name}</legend>
    <label>Имя выхода<input value={n.name} onChange={e=>{const name=nameOf(e.target.value);if(name&&!chain.nodes.some((v,j)=>j!==i&&v.name===name))node(i,{name});}}/></label>
    {number("Длина",n.length,length=>node(i,{length}),1,10000)}{number("Угол покоя, °",n.rest,rest=>node(i,{rest}),-180,180)}{space("Система покоя",n.restSpace,restSpace=>node(i,{restSpace}))}
    {number("Min угол, °",n.min,min=>node(i,{min}),-180,n.max)}{number("Max угол, °",n.max,max=>node(i,{max}),n.min,180)}{space("Система ограничений",n.limitSpace,limitSpace=>node(i,{limitSpace}))}
    {number("Жёсткость",n.stiffness,stiffness=>node(i,{stiffness}),0,1000)}{number("Демпфирование",n.damping,damping=>node(i,{damping}),0,100)}
    <label>Режим выхода<select value={n.output} onChange={e=>node(i,{output:e.target.value as PhysicsNode["output"]})}><option value="angle">Угол, °</option><option value="sin">sin(угла), −1…1</option><option value="projection">Длина × sin(угла)</option><option value="normalized">Угол по ограничениям, −1…1</option></select></label>{space("Система выхода",n.outputSpace,outputSpace=>node(i,{outputSpace}))}
    <code>{module.name}.{chain.name}.{n.name}</code><button onClick={()=>patch({nodes:chain.nodes.filter((_,j)=>j!==i)})}>Удалить узел</button>
   </fieldset>)}
   <button onClick={()=>{let name="tip",i=1;while(chain.nodes.some(n=>n.name===name))name=`node_${i++}`;patch({nodes:[...chain.nodes,newPhysicsNode(name)]});}}>+ Узел</button>
  </>}
 </div>;
}
