import {ParamPicker} from './ParamPicker';
import {scalarValue} from '../engine/scalarValue';
/** Universal numeric data control. Bindings stay names in the saved model. */
export function ScalarField({value,binding,onCommit,min,max,nullable=false,title}:{value:number|null;binding?:string;onCommit:(value:number|string|null)=>void;min?:number;max?:number;nullable?:boolean;title?:string}){
 return <ParamPicker value={binding??(value===null?'':String(value))} title={title} placeholder={nullable?'Без ограничения':'Число или переменная'} accept={text=>(nullable&&!text)||scalarValue(text)!==null} onChange={text=>{
  if(nullable&&!text){onCommit(null);return;}
  const parsed=scalarValue(text);if(parsed===null)return;
  onCommit(typeof parsed==='number'?Math.max(min??-Infinity,Math.min(max??Infinity,parsed)):parsed);
 }}/>;
}
export function scalarPatch<T extends {bindings?:Record<string,string>}>(owner:T,key:keyof T & string,value:number|string|null):Partial<T>{
 const bindings={...owner.bindings};
 if(typeof value==='string'){bindings[key]=value;return {bindings} as Partial<T>;}
 delete bindings[key];
 return {[key]:value,bindings:Object.keys(bindings).length?bindings:undefined} as Partial<T>;
}
