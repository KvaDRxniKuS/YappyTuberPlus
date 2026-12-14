import {createLinkEndpoint} from './linkEndpoint';
import {isTauri} from '../overlay/window';
export interface LinkMessage {session:string;host:string;type:string;[key:string]:any}
export interface LinkBus {send:(message:LinkMessage)=>void;close:()=>void}
export async function createLinkBus(session:string,receive:(message:LinkMessage)=>void):Promise<LinkBus>{
 const endpoint=createLinkEndpoint(session,receive);
 if(isTauri()){const {listen,emit}=await import('@tauri-apps/api/event');const stop=await listen<LinkMessage>('yappy://workspace',e=>endpoint.accept(e.payload));return {send:m=>{void emit('yappy://workspace',endpoint.encode(m));},close:()=>{endpoint.close();stop();}};}
 const channel=new BroadcastChannel(`yappy.workspace.${session}`);channel.onmessage=e=>endpoint.accept(e.data);return {send:m=>channel.postMessage(endpoint.encode(m)),close:()=>{endpoint.close();channel.close();}};
}
export function flushEditors(){const element=document.activeElement;if(element instanceof HTMLElement&&element.matches('input,textarea,select,[contenteditable=true]'))element.blur();window.dispatchEvent(new Event('yappy-flush-editors'));}
