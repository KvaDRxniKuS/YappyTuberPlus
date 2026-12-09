import {scalarValue} from "../engine/scalarValue";
import {ScalarField,scalarPatch} from "./ScalarField";
import {SourcePicker} from "./SourcePicker";
import {PhysicsWorkspace} from "./PhysicsWorkspace";
import {PhysicsPreview} from "./PhysicsPreview";
import {instanceInputs} from "../modules/values";
import {inputRange} from "../modules/registry";
import {useEffect,useState} from "react";
import type {ModuleConfig,ModuleInstance} from "../types";
import {newPhysicsChain,newPhysicsNode,physicsChains,physicsDescendants,reparentPhysicsNode,removePhysicsNode,physicsPreview,physicsTest,type PhysicsChain,type PhysicsNode,type PhysicsSource} from "../modules/physics";
const nameOf=(s:string)=>s.replace(/[^A-Za-z0-9_]/g,"").replace(/^[0-9]+/,"");
export function PhysicsEditor({module,modules,variables=[],onConfig}:{module:ModuleInstance;modules:ModuleInstance[];variables?:string[];onConfig:(config:ModuleConfig,label:string)=>void}){
 const [selectedNode,setSelectedNode]=useState<string|null|undefined>(null);
 const parameters=[...variables.map(name=>({name,min:-1,max:1})),...modules.flatMap(m=>instanceInputs(m).map(spec=>({name:`${m.name}.${spec.name}`,...inputRange(m,spec)})))];
 const chains=physicsChains(module),[selected,setSelected]=useState(0),[,refresh]=useState(0),[testing,setTesting]=useState(false),[turnRange,setTurnRange]=useState({min:-180,max:180});
 const chain=chains[selected],key=`${module.name}.${chain?.name}`;
 useEffect(()=>{const timer=setInterval(()=>refresh(n=>n+1),50);return()=>clearInterval(timer);},[]);
 useEffect(()=>{setTesting(false);setSelectedNode(null);return()=>{physicsTest.delete(key);};},[key]);
 const save=(next:PhysicsChain[])=>onConfig({...module.config,chains:next},"Настройка физики");
 const patch=(next:Partial<PhysicsChain>)=>save(chains.map((c,i)=>i===selected?{...c,...next}:c));
 const node=(index:number,next:Partial<PhysicsNode>)=>patch({nodes:chain.nodes.map((n,i)=>i===index?{...n,...next}:n)});
 function data<T extends {bindings?:Record<string,string>}>(label:string,owner:T,key:keyof T & string,change:(patch:Partial<T>)=>void,min?:number,max?:number,nullable=false){
  return <label className="physics-field"><span>{label}</span><ScalarField value={owner[key] as number|null} binding={owner.bindings?.[key]} title={label} min={min} max={max} nullable={nullable} onCommit={value=>change(scalarPatch(owner,key,value))}/></label>;
 }
 const space=(label:string,value:string,change:(s:"parent"|"world")=>void)=><label className="physics-field"><span>{label}</span><select value={value} onChange={e=>change(e.target.value as "parent"|"world")}><option value="parent">Родитель</option><option value="world">Мир</option></select></label>;
 const nodeNames=chain?.nodes.map(n=>n.name).join('|');
 useEffect(()=>{if(selectedNode&&chain&&!chain.nodes.some(n=>n.name===selectedNode))setSelectedNode(null);},[nodeNames,selectedNode]);
 const active=chain?.nodes.find(n=>n.name===selectedNode);
 const addChild=(parent:string|null)=>{let i=(chain?.nodes.length??0)+1,name=`node_${i}`;while(chain.nodes.some(n=>n.name===name))name=`node_${++i}`;patch({nodes:[...chain.nodes,{...newPhysicsNode(name),parent}]});setSelectedNode(name);};
 const remove=(name:string)=>{const n=chain.nodes.find(n=>n.name===name);patch({nodes:removePhysicsNode(chain,name)});if(selectedNode===name)setSelectedNode(n?.parent??null);};
 const rename=(old:string,name:string)=>{if(!name||chain.nodes.some(n=>n.name===name))return;patch({nodes:chain.nodes.map(n=>({...n,name:n.name===old?name:n.name,parent:n.parent===old?name:n.parent}))});setSelectedNode(name);};
 const test=physicsTest.get(key)??{x:0,y:0,rotation:0};
 return <div className="physics-editor">
  <p>Ось покоя 0° направлена вниз, +90° влево (как поворот спрайта). Выход узла: <code>{module.name}.{chain?.name??"цепочка"}.имя</code>. Выберите звено или основание на канве.</p>
  <div className="physics-actions"><select aria-label="Цепочка физики" value={selected} onChange={e=>setSelected(Number(e.target.value))}>{chains.map((c,i)=><option key={i} value={i}>{c.name}</option>)}</select><button onClick={()=>{let name="chain";let i=1;while(chains.some(c=>c.name===name))name=`chain_${i++}`;save([...chains,newPhysicsChain(name)]);setSelected(chains.length);}}>+ Цепочка</button>{chain&&<button onClick={()=>{save(chains.filter((_,i)=>i!==selected));setSelected(Math.max(0,selected-1));}}>Удалить цепочку</button>}</div>
  {chain&&<>
   <label>Имя цепочки<input key={key} defaultValue={chain.name} onBlur={e=>{const name=nameOf(e.target.value);if(name&&name!==chain.name&&!chains.some((c,i)=>i!==selected&&c.name===name))patch({name});else e.target.value=chain.name;}} onKeyDown={e=>{if(e.key==="Enter")e.currentTarget.blur();if(e.key==="Escape"){e.currentTarget.value=chain.name;e.currentTarget.blur();}}}/></label>
   <PhysicsWorkspace canvas={<PhysicsPreview key={key} chain={chain} chainKey={key} selectedNode={selectedNode} onSelect={setSelectedNode} testing={testing} onTestingChange={enabled=>{setTesting(enabled);const root=physicsPreview.get(key)?.[0];physicsTest.set(key,{...test,...(enabled&&root?{x:root.x,y:root.y}:{}),xyEnabled:enabled});}}/>}>
   <section className="physics-inspector" aria-label="Настройки выбранного звена">
    <div className="physics-actions"><strong>{active?`Звено: ${active.name}`:selectedNode===null?'Основание':'Выберите звено или основание'}</strong><button onClick={()=>setSelectedNode(null)}>К основанию</button></div>
    {selectedNode===null&&<>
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
    </>}
   {active&&(()=>{const n=active,i=chain.nodes.indexOf(n);return <fieldset key={n.name}>
    <legend>Параметры звена</legend>
    <label className="physics-field"><span>Выход: {module.name}.{chain.name}.</span><input aria-label="Имя выхода звена" defaultValue={n.name} onBlur={e=>{const name=nameOf(e.target.value);if(name!==n.name)rename(n.name,name);e.target.value=name&&(!chain.nodes.some(v=>v.name===name)||name===n.name)?name:n.name;}} onKeyDown={e=>{if(e.key==='Enter')e.currentTarget.blur();}}/></label>
    {data("Длина",n,"length",p=>node(i,p),1,10000)}
    <div className="physics-row">{space("Покой",n.restSpace,restSpace=>node(i,{restSpace}))}{data("Угол, °",n,"rest",p=>node(i,p),-180,180)}</div>
    <div className="physics-limit">{space("Ограничение угла",n.limitSpace,limitSpace=>node(i,{limitSpace}))}<div className="physics-bounds">{data("Минимальный угол",n,"min",p=>node(i,p),-180,180,true)}{data("Максимальный угол",n,"max",p=>node(i,p),-180,180,true)}</div></div>
    <div className="physics-row">{data("Жёсткость",n,"stiffness",p=>node(i,p),0,1000)}{data("Демпфирование",n,"damping",p=>node(i,p),0,100)}</div>
    <div className="physics-row">{space("Выход",n.outputSpace,outputSpace=>node(i,{outputSpace}))}<label className="physics-field"><span>Формат выхода</span><select aria-label="Режим выхода" value={n.output} onChange={e=>node(i,{output:e.target.value as PhysicsNode["output"]})}><option value="angle">Угол, °</option><option value="sin">sin(угла), −1…1</option><option value="projection">Длина × sin(угла)</option><option value="normalized">По ограничениям, −1…1</option></select></label></div>
    <button className="physics-delete" aria-label="Удалить звено — дети перейдут к родителю" title="Дети перейдут к родителю" onClick={()=>remove(n.name)}>Удалить звено</button>
   </fieldset>;})()}
   {active&&<div className="physics-parent" aria-label="Родитель выбранного звена">
    <div className="physics-row"><div className="physics-field"><span>Родитель</span><SourcePicker emptyLabel="Основание" placeholder="Родитель звена" value={active.parent??''} options={[{value:'',label:'Основание'},...chain.nodes.filter(v=>!physicsDescendants(chain.nodes,active.name).has(v.name)).map(v=>({value:v.name,label:v.name}))]} onChange={value=>patch({nodes:reparentPhysicsNode(chain,active.name,value||null)})}/></div><button onClick={()=>setSelectedNode(active.parent??null)}>Перейти к родителю</button></div>
    <small>Смена родителя переносит всю ветку. Угол покоя сохраняется; привязка относительного угла при переносе заменяется числом.</small>
   </div>}
   {selectedNode!==undefined&&<div className="physics-children"><div className="physics-actions"><strong>Непосредственные потомки</strong><button onClick={()=>addChild(active?.name??null)}>+ Дочернее звено</button></div>
    {chain.nodes.filter(n=>(n.parent??null)===(active?.name??null)).map(n=><div className="physics-child" key={n.name}><button onClick={()=>setSelectedNode(n.name)}>{n.name}</button><button aria-label={`Удалить звено ${n.name}`} onClick={()=>remove(n.name)}>Удалить</button></div>)}
    {!chain.nodes.some(n=>(n.parent??null)===(active?.name??null))&&<small>Нет дочерних звеньев</small>}
   </div>}
   </section>
   </PhysicsWorkspace>
  </>}
 </div>;
}
