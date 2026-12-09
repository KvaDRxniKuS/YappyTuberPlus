import {scalarValue} from "../engine/scalarValue";
import {ScalarField,scalarPatch} from "./ScalarField";
import {SourcePicker} from "./SourcePicker";
import {moveItem,NODE_DRAG} from "./orderedLayout";
import {PhysicsPreview} from "./PhysicsPreview";
import {instanceInputs} from "../modules/values";
import {inputRange} from "../modules/registry";
import {useEffect,useState,useRef} from "react";
import type {ModuleConfig,ModuleInstance} from "../types";
import {newPhysicsChain,newPhysicsNode,physicsChains,physicsPreview,physicsTest,type PhysicsChain,type PhysicsNode,type PhysicsSource} from "../modules/physics";
const nameOf=(s:string)=>s.replace(/[^A-Za-z0-9_]/g,"").replace(/^[0-9]+/,"");
export function PhysicsEditor({module,modules,variables=[],onConfig}:{module:ModuleInstance;modules:ModuleInstance[];variables?:string[];onConfig:(config:ModuleConfig,label:string)=>void}){
 const dragNode=useRef<number|null>(null);
 const parameters=[...variables.map(name=>({name,min:-1,max:1})),...modules.flatMap(m=>instanceInputs(m).map(spec=>({name:`${m.name}.${spec.name}`,...inputRange(m,spec)})))];
 const chains=physicsChains(module),[selected,setSelected]=useState(0),[,refresh]=useState(0),[testing,setTesting]=useState(false),[turnRange,setTurnRange]=useState({min:-180,max:180});
 const chain=chains[selected],key=`${module.name}.${chain?.name}`;
 useEffect(()=>{const timer=setInterval(()=>refresh(n=>n+1),50);return()=>clearInterval(timer);},[]);
 useEffect(()=>{setTesting(false);return()=>{physicsTest.delete(key);};},[key]);
 const save=(next:PhysicsChain[])=>onConfig({...module.config,chains:next},"Настройка физики");
 const patch=(next:Partial<PhysicsChain>)=>save(chains.map((c,i)=>i===selected?{...c,...next}:c));
 const node=(index:number,next:Partial<PhysicsNode>)=>patch({nodes:chain.nodes.map((n,i)=>i===index?{...n,...next}:n)});
 function data<T extends {bindings?:Record<string,string>}>(label:string,owner:T,key:keyof T & string,change:(patch:Partial<T>)=>void,min?:number,max?:number,nullable=false){
  return <label className="physics-field"><span>{label}</span><ScalarField value={owner[key] as number|null} binding={owner.bindings?.[key]} title={label} min={min} max={max} nullable={nullable} onCommit={value=>change(scalarPatch(owner,key,value))}/></label>;
 }
 const space=(label:string,value:string,change:(s:"parent"|"world")=>void)=><label className="physics-field"><span>{label}</span><select value={value} onChange={e=>change(e.target.value as "parent"|"world")}><option value="parent">Родитель</option><option value="world">Мир</option></select></label>;
 const test=physicsTest.get(key)??{x:0,y:0,rotation:0};
 return <div className="physics-editor">
  <p>Ось покоя 0° направлена вниз, +90° влево (как поворот спрайта). Выход узла: <code>{module.name}.{chain?.name??"цепочка"}.имя</code>. Для MVP используйте буквенные имена.</p>
  <div className="physics-actions"><select aria-label="Цепочка физики" value={selected} onChange={e=>setSelected(Number(e.target.value))}>{chains.map((c,i)=><option key={i} value={i}>{c.name}</option>)}</select><button onClick={()=>{let name="chain";let i=1;while(chains.some(c=>c.name===name))name=`chain_${i++}`;save([...chains,newPhysicsChain(name)]);setSelected(chains.length);}}>+ Цепочка</button>{chain&&<button onClick={()=>{save(chains.filter((_,i)=>i!==selected));setSelected(Math.max(0,selected-1));}}>Удалить цепочку</button>}</div>
  {chain&&<>
   <label>Имя цепочки<input key={key} defaultValue={chain.name} onBlur={e=>{const name=nameOf(e.target.value);if(name&&name!==chain.name&&!chains.some((c,i)=>i!==selected&&c.name===name))patch({name});else e.target.value=chain.name;}} onKeyDown={e=>{if(e.key==="Enter")e.currentTarget.blur();if(e.key==="Escape"){e.currentTarget.value=chain.name;e.currentTarget.blur();}}}/></label>
   <PhysicsPreview key={key} chain={chain} chainKey={key} testing={testing} onTestingChange={enabled=>{setTesting(enabled);const root=physicsPreview.get(key)?.[0];physicsTest.set(key,{...test,...(enabled&&root?{x:root.x,y:root.y}:{}),xyEnabled:enabled});}}/>
   <div className="physics-test-turn"><label><input type="checkbox" checked={!!test.rotationEnabled} onChange={e=>{physicsTest.set(key,{...test,rotationEnabled:e.target.checked,rotation:Math.max(turnRange.min,Math.min(turnRange.max,0))});refresh(n=>n+1);}}/>Тест поворота: {test.rotation.toFixed(1)}°</label>
    <div className="physics-range"><input aria-label="Нижняя граница тестового поворота" type="number" value={turnRange.min} onChange={e=>{const min=Math.min(turnRange.max,Number(e.target.value));setTurnRange(r=>({...r,min}));physicsTest.set(key,{...test,rotation:Math.max(min,test.rotation)});}}/><input aria-label="Тестовый поворот" type="range" min={turnRange.min} max={turnRange.max} step="0.1" value={test.rotation} disabled={!test.rotationEnabled} onChange={e=>{physicsTest.set(key,{...test,rotation:Number(e.target.value)});refresh(n=>n+1);}}/><input aria-label="Верхняя граница тестового поворота" type="number" value={turnRange.max} onChange={e=>{const max=Math.max(turnRange.min,Number(e.target.value));setTurnRange(r=>({...r,max}));physicsTest.set(key,{...test,rotation:Math.min(max,test.rotation)});}}/></div>
   </div>
   <div className="physics-grid">{(["x","y","rotation"] as const).map(axis=><fieldset key={axis}><legend>{axis==="rotation"?"Вращение":`Смещение ${axis.toUpperCase()}`}</legend>
    {data("Масштаб нормализованных входов",chain,axis==="x"?"gainX":axis==="y"?"gainY":"gainRotation",patch)}
    {chain[axis].map((s,i)=>{const update=(p:Partial<PhysicsSource>)=>patch({[axis]:chain[axis].map((v,j)=>j===i?{...v,...p}:v)});return <div className="physics-source" key={i}>
     <div className="physics-source-choice"><span>Значение или переменная</span><SourcePicker placeholder={axis==="rotation"?"Угол в градусах или переменная":"Смещение в пикселях или переменная"} value={s.param} options={parameters.map(p=>({value:p.name}))} allowCustom onChange={param=>{const meta=parameters.find(p=>p.name===param);update({param,...(typeof scalarValue(param)==='number'?{mode:"sum" as const}:{}),...(meta?{min:meta.min,max:meta.max}:{})});}}/></div>
     <div className="physics-row physics-source-settings">{data("Минимум источника",s,"min",update)}{data("Максимум источника",s,"max",update)}{data("Вес",s,"weight",update)}</div>
     <select aria-label="Смешивание источника" value={s.mode} onChange={e=>update({mode:e.target.value as PhysicsSource["mode"]})}><option value="sum">Сумма (пиксели / градусы)</option><option value="average">Нормализованный</option></select>
     <label><input type="checkbox" checked={s.invert} onChange={e=>update({invert:e.target.checked})}/>Инверсия</label><button onClick={()=>patch({[axis]:chain[axis].filter((_,j)=>j!==i)})}>Убрать вход</button>
    </div>;})}
    <button onClick={()=>patch({[axis]:[...chain[axis],{param:"",min:-1,max:1,invert:false,weight:1,mode:"sum"}]})}>+ Источник</button>
   </fieldset>)}</div>
   <div className="physics-grid physics-nodes">{chain.nodes.map((n,i)=><fieldset key={i} onDragOver={e=>{if(e.dataTransfer.types.includes(NODE_DRAG))e.preventDefault();}} onDrop={e=>{if(!e.dataTransfer.types.includes(NODE_DRAG)||dragNode.current===null)return;e.preventDefault();e.stopPropagation();const r=e.currentTarget.getBoundingClientRect(),from=dragNode.current;const source=e.currentTarget.parentElement?.children[from]?.getBoundingClientRect();const after=source&&Math.abs(source.top-r.top)<20?e.clientX>r.left+r.width/2:e.clientY>r.top+r.height/2;patch({nodes:moveItem(chain.nodes,from,i,after)});dragNode.current=null;}}><legend className="physics-node-title"><button type="button" className="order-handle" draggable title="Перетащить узел" onDragStart={e=>{dragNode.current=i;e.dataTransfer.setData(NODE_DRAG,String(i));e.dataTransfer.effectAllowed="move";}} onDragEnd={()=>{dragNode.current=null;}}>⠿</button><label><span>Узел {i+1}:</span><span className="physics-node-path" title={`${module.name}.${chain.name}.${n.name}`}><code className="physics-node-prefix">{module.name}.{chain.name}.</code><input aria-label={`Имя выхода узла ${i+1}`} value={n.name} onChange={e=>{const name=nameOf(e.target.value);if(name&&!chain.nodes.some((v,j)=>j!==i&&v.name===name))node(i,{name});}}/></span></label></legend>
    {data("Длина",n,"length",p=>node(i,p),1,10000)}
    <div className="physics-row">{space("Покой",n.restSpace,restSpace=>node(i,{restSpace}))}{data("Угол, °",n,"rest",p=>node(i,p),-180,180)}</div>
    <div className="physics-limit">{space("Ограничение угла",n.limitSpace,limitSpace=>node(i,{limitSpace}))}<div className="physics-bounds">{data("Минимальный угол",n,"min",p=>node(i,p),-180,180,true)}{data("Максимальный угол",n,"max",p=>node(i,p),-180,180,true)}</div></div>
    <div className="physics-row">{data("Жёсткость",n,"stiffness",p=>node(i,p),0,1000)}{data("Демпфирование",n,"damping",p=>node(i,p),0,100)}</div>
    <div className="physics-row">{space("Выход",n.outputSpace,outputSpace=>node(i,{outputSpace}))}<label className="physics-field"><span>Формат выхода</span><select aria-label="Режим выхода" value={n.output} onChange={e=>node(i,{output:e.target.value as PhysicsNode["output"]})}><option value="angle">Угол, °</option><option value="sin">sin(угла), −1…1</option><option value="projection">Длина × sin(угла)</option><option value="normalized">По ограничениям, −1…1</option></select></label></div>
    <button onClick={()=>patch({nodes:chain.nodes.filter((_,j)=>j!==i)})}>Удалить узел</button>
   </fieldset>)}</div>
   <button onClick={()=>{let i=chain.nodes.length+1,name=`node_${i}`;while(chain.nodes.some(n=>n.name===name))name=`node_${++i}`;patch({nodes:[...chain.nodes,newPhysicsNode(name)]});}}>+ Узел</button>
  </>}
 </div>;
}
