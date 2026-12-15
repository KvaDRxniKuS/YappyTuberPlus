import {ObjectTreePicker} from '../components/ObjectTreePicker';
import React from 'react';
import {RightPanel} from '../components/RightPanel';
import {TreePanel} from '../components/TreePanel';
import {Scene} from '../components/Scene';
import {Inspector} from '../components/Inspector';
const components={ObjectTreePicker,RightPanel,TreePanel,Scene,Inspector};
export type WireValue=null|boolean|string|number|{tag:'ref';path:string;value:WireValue}|{tag:'undefined'}|{tag:'callback';path:string}|{tag:'array';items:WireValue[]}|{tag:'object';entries:[string,WireValue][]}|{tag:'element';type:string;key:string|null;props:WireValue};
export type Callbacks=Map<string,(...args:any[])=>unknown>;
/** No eval/module loading from the wire. Only explicit component and property types. */
export function encodePanel(value:unknown,callbacks:Callbacks,path='root',depth=0):WireValue {
 if(depth>100)throw new Error('Panel data exceeds nesting limit');
 if(value===null||typeof value==='string'||typeof value==='boolean'||typeof value==='number')return value;
 if(value===undefined)return {tag:'undefined'};
 if(typeof value==='function'){callbacks.set(path,value as (...args:any[])=>unknown);return {tag:'callback',path};}
 if(React.isValidElement(value)){
  const type=typeof value.type==='string'?`html:${value.type}`:value.type===React.Fragment?'fragment':Object.entries(components).find(([,component])=>component===value.type)?.[0];
  if(!type)throw new Error('Unsupported linked component');
  return {tag:'element',type,key:value.key,props:encodePanel(value.props,callbacks,`${path}.props`,depth+1)};
 }
 if(path.endsWith('.frameRef')&&value&&typeof value==='object'&&'current' in value)return {tag:'ref',path,value:null};
 if(Array.isArray(value))return {tag:'array',items:value.map((v,i)=>encodePanel(v,callbacks,`${path}.${i}`,depth+1))};
 if(typeof value==='object')return {tag:'object',entries:Object.entries(value).map(([key,v])=>[key,encodePanel(v,callbacks,`${path}.${key}`,depth+1)])};
 throw new Error('Unsupported linked value');
}
export interface WireCallbacks {current:(path:string,args:unknown[])=>unknown;values:Map<string,(...args:unknown[])=>unknown>}
export function decodePanel(value:WireValue,call:(path:string,args:unknown[])=>unknown,depth=0,refs?:Map<string,{current:any}>,callbacks?:WireCallbacks):any {
 if(depth>100)throw new Error('Panel data exceeds nesting limit');
 if(value===null||typeof value!=='object')return value;
 if(value.tag==='ref'){let ref=refs?.get(value.path);if(!ref){ref={current:null};refs?.set(value.path,ref);}if(value.value!==null)ref.current=decodePanel(value.value,call,depth+1,refs,callbacks);return ref;}
 if(value.tag==='undefined')return undefined;
 if(value.tag==='callback'){const path=value.path;if(!callbacks)return (...args:unknown[])=>call(path,args);let handler=callbacks.values.get(path);if(!handler){const registry=callbacks;handler=(...args:unknown[])=>registry.current(path,args);registry.values.set(path,handler);}return handler;}
 if(value.tag==='array')return value.items.map(v=>decodePanel(v,call,depth+1,refs,callbacks));
 if(value.tag==='object')return Object.fromEntries(value.entries.filter(([key])=>!['__proto__','constructor','prototype'].includes(key)).map(([key,v])=>[key,decodePanel(v,call,depth+1,refs,callbacks)]));
 if(value.tag==='element'){
  const type=value.type==='fragment'?React.Fragment:value.type.startsWith('html:')?value.type.slice(5):Object.hasOwn(components,value.type)?components[value.type as keyof typeof components]:null;
  if(!type||typeof type==='string'&&!/^[a-z][a-z0-9-]*$/.test(type))throw new Error('Unsupported linked component');
  return React.createElement(type as React.ElementType,{...decodePanel(value.props,call,depth+1,refs,callbacks),key:value.key});
 }
 throw new Error('Unsupported wire value');
}
