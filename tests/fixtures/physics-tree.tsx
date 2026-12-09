import React,{useState} from 'react';
import {createRoot} from 'react-dom/client';
import {PhysicsEditor} from '../../src/components/PhysicsEditor';
import {newPhysicsChain,newPhysicsNode} from '../../src/modules/physics';
import type {ModuleInstance} from '../../src/types';
import '../../src/styles.css';
function Harness(){
 const [module,setModule]=useState<ModuleInstance>({name:'physics',type:'physics',enabled:true,config:{chains:[{...newPhysicsChain(),nodes:[newPhysicsNode('stem'),{...newPhysicsNode('left'),parent:'stem',rest:40},{...newPhysicsNode('right'),parent:'stem',rest:-40},{...newPhysicsNode('tip'),parent:'left',rest:10}]}]}} as unknown as ModuleInstance);
 return <div className="module-card" style={{width:'min(780px, calc(100vw - 32px))',margin:16,boxSizing:'border-box'}}><PhysicsEditor module={module} modules={[module]} onConfig={config=>setModule(m=>({...m,config}))}/><output data-testid="config" style={{display:'none'}}>{JSON.stringify(module.config)}</output></div>;
}
createRoot(document.getElementById('root')!).render(<Harness/>);
