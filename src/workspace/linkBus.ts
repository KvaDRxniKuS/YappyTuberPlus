import {recordLinkSend} from './linkMetrics';
import {linkedWindowLabel} from './linkedWindow';
import {createLinkEndpoint} from './linkEndpoint';
import {isTauri} from '../overlay/window';
export interface LinkMessage {session:string;host:string;type:string;[key:string]:any}
export interface LinkBus {readonly endpointId:string;send:(message:LinkMessage)=>void;close:()=>void}
export function nativeLinkTarget(host:string,isChild:boolean){return isChild?'main':linkedWindowLabel(host);}
export async function createLinkBus(session:string,receive:(message:LinkMessage)=>void):Promise<LinkBus>{
 const endpoint=createLinkEndpoint(session,receive);
 if(isTauri()){const {listen,emitTo}=await import('@tauri-apps/api/event');const isChild=new URLSearchParams(location.search).has('linkedPanel');const stop=await listen<LinkMessage>('yappy://workspace',e=>endpoint.accept(e.payload));return {endpointId:endpoint.id,send:m=>{recordLinkSend(m.type);void emitTo(nativeLinkTarget(m.host,isChild),'yappy://workspace',endpoint.encode(m)).catch(error=>console.error('Workspace transport failed',error));},close:()=>{endpoint.close();stop();}};}
 const channel=new BroadcastChannel(`yappy.workspace.${session}`);channel.onmessage=e=>endpoint.accept(e.data);return {endpointId:endpoint.id,send:m=>{recordLinkSend(m.type);channel.postMessage(endpoint.encode(m));},close:()=>{endpoint.close();channel.close();}};
}
export function flushEditors(){const element=document.activeElement;if(element instanceof HTMLElement&&element.matches('input,textarea,select,[contenteditable=true]'))element.blur();window.dispatchEvent(new Event('yappy-flush-editors'));}
