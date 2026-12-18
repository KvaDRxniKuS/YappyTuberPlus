import type {ImmutableWireCache} from './immutableWireCache';
import {AssistantPanel} from '../components/AssistantPanel';
import {StreamedLinkedFrame} from './linkedFrame';
import {ObjectTreePicker} from '../components/ObjectTreePicker';
import React from 'react';
import {RightPanel} from '../components/RightPanel';
import {TreePanel} from '../components/TreePanel';
import {Scene} from '../components/Scene';
import {Inspector} from '../components/Inspector';
const components={ObjectTreePicker,RightPanel,TreePanel,Scene,Inspector,AssistantPanel};
const LIVE_FRAME=Symbol('linked-live-frame');
export type WireValue=null|boolean|string|number|{tag:'live-frame'}|{tag:'alias';path:string}|{tag:'ref';path:string;value:WireValue}|{tag:'undefined'}|{tag:'callback';path:string}|{tag:'array';items:WireValue[]}|{tag:'object';entries:[string,WireValue][]}|{tag:'element';type:string;key:string|null;props:WireValue};
export type Callbacks=Map<string,(...args:any[])=>unknown>;
// Immutable project views often repeat these same large values in nested panels.
const sharedSnapshotValue=(path:string)=>/\.props\.(?:frame|objects|modules|canvas)$/.test(path);
/** No eval/module loading from the wire. Only explicit component and property types. */
export function encodePanel(value:unknown,callbacks:Callbacks,path='root',depth=0,frames=new WeakMap<object,string>(),streamFrames=false,stable?:ImmutableWireCache):WireValue {
 if(depth>100)throw new Error('Panel data exceeds nesting limit');
 if(value===null||typeof value==='string'||typeof value==='boolean'||typeof value==='number')return value;
 if(value===undefined)return {tag:'undefined'};
 if(typeof value==='function'){callbacks.set(path,value as (...args:any[])=>unknown);return {tag:'callback',path};}
 if(value&&typeof value==='object'&&sharedSnapshotValue(path)){const first=frames.get(value);if(first)return {tag:'alias',path:first};}
 if(value&&typeof value==='object'){const cached=stable?.get(value,path);if(cached){if(sharedSnapshotValue(path))frames.set(value,path);return cached;}}
 if(React.isValidElement(value)){
  const type=typeof value.type==='string'?`html:${value.type}`:value.type===React.Fragment?'fragment':Object.entries(components).find(([,component])=>component===value.type)?.[0];
  if(!type)throw new Error('Unsupported linked component');
  const stream=streamFrames&&(type==='RightPanel'||type==='Inspector');
  const source=stream?{...(value.props as object),frame:null}:value.props;
  const props=encodePanel(source,callbacks,`${path}.props`,depth+1,frames,streamFrames,stable);
  if(stream&&props&&typeof props==='object'&&props.tag==='object')props.entries=props.entries.map(([key,item])=>[key,key==='frame'?{tag:'live-frame'}:item]);
  return {tag:'element',type,key:value.key,props};
 }
 if(path.endsWith('.frameRef')&&value&&typeof value==='object'&&'current' in value)return {tag:'ref',path,value:null};
 if(Array.isArray(value)){const result:WireValue={tag:'array',items:value.map((v,i)=>encodePanel(v,callbacks,`${path}.${i}`,depth+1,frames,streamFrames,stable))};if(sharedSnapshotValue(path))frames.set(value,path);stable?.set(value,path,result);return result;}
 if(typeof value==='object'){const result:WireValue={tag:'object',entries:Object.entries(value).map(([key,v])=>[key,encodePanel(v,callbacks,`${path}.${key}`,depth+1,frames,streamFrames,stable)])};if(sharedSnapshotValue(path))frames.set(value,path);stable?.set(value,path,result);return result;}
 throw new Error('Unsupported linked value');
}
/** Only snapshots use streamed-frame markers; RPC values remain ordinary wire data. */
export function encodeLinkedPanel(value:unknown,callbacks:Callbacks,stable?:ImmutableWireCache){return encodePanel(value,callbacks,'root',0,new WeakMap(),true,stable);}
export interface WireCallbacks {current:(path:string,args:unknown[])=>unknown;values:Map<string,(...args:unknown[])=>unknown>}
export function decodePanel(value:WireValue,call:(path:string,args:unknown[])=>unknown,depth=0,refs?:Map<string,{current:any}>,callbacks?:WireCallbacks,aliases=new Map<string,unknown>(),path='root'):any {
 if(depth>100)throw new Error('Panel data exceeds nesting limit');
 if(value===null||typeof value!=='object')return value;
 if(value.tag==='live-frame')return LIVE_FRAME;
 if(value.tag==='alias'){if(!aliases.has(value.path))throw new Error('Unknown linked snapshot alias');return aliases.get(value.path);}
 if(value.tag==='ref'){let ref=refs?.get(value.path);if(!ref){ref={current:null};refs?.set(value.path,ref);}if(value.value!==null)ref.current=decodePanel(value.value,call,depth+1,refs,callbacks);return ref;}
 if(value.tag==='undefined')return undefined;
 if(value.tag==='callback'){const path=value.path;if(!callbacks)return (...args:unknown[])=>call(path,args);let handler=callbacks.values.get(path);if(!handler){const registry=callbacks;handler=(...args:unknown[])=>registry.current(path,args);registry.values.set(path,handler);}return handler;}
 if(value.tag==='array'){const result=value.items.map((v,i)=>decodePanel(v,call,depth+1,refs,callbacks,aliases,`${path}.${i}`));if(sharedSnapshotValue(path))aliases.set(path,result);return result;}
 if(value.tag==='object'){const result=Object.fromEntries(value.entries.filter(([key])=>!['__proto__','constructor','prototype'].includes(key)).map(([key,v])=>[key,decodePanel(v,call,depth+1,refs,callbacks,aliases,`${path}.${key}`)]));if(sharedSnapshotValue(path))aliases.set(path,result);return result;}
 if(value.tag==='element'){
  const type=value.type==='fragment'?React.Fragment:value.type.startsWith('html:')?value.type.slice(5):Object.hasOwn(components,value.type)?components[value.type as keyof typeof components]:null;
  if(!type||typeof type==='string'&&!/^[a-z][a-z0-9-]*$/.test(type))throw new Error('Unsupported linked component');
  const props=decodePanel(value.props,call,depth+1,refs,callbacks,aliases,`${path}.props`);
  if(props?.frame===LIVE_FRAME&&(value.type==='RightPanel'||value.type==='Inspector'))return React.createElement(StreamedLinkedFrame,{component:type as React.ElementType,componentProps:props,key:value.key});
  return React.createElement(type as React.ElementType,{...props,key:value.key});
 }
 throw new Error('Unsupported wire value');
}
