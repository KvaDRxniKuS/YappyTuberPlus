import {isTauri} from '../overlay/window';
export interface LinkMessage {session:string;host:string;type:string;[key:string]:any}
export interface LinkBus {send:(message:LinkMessage)=>void;close:()=>void}
export async function createLinkBus(session:string,receive:(message:LinkMessage)=>void):Promise<LinkBus>{
 const valid=(message:unknown)=>{if(message&&typeof message==='object'){const m=message as LinkMessage;if(m.session===session&&typeof m.host==='string'&&typeof m.type==='string')receive(m);}};
 if(isTauri()){const {listen,emit}=await import('@tauri-apps/api/event');const stop=await listen<LinkMessage>('yappy://workspace',e=>valid(e.payload));return {send:m=>{void emit('yappy://workspace',m);},close:stop};}
 const channel=new BroadcastChannel(`yappy.workspace.${session}`);channel.onmessage=e=>valid(e.data);return {send:m=>channel.postMessage(m),close:()=>channel.close()};
}
export function flushEditors(){const element=document.activeElement;if(element instanceof HTMLElement&&element.matches('input,textarea,select,[contenteditable=true]'))element.blur();window.dispatchEvent(new Event('yappy-flush-editors'));}
