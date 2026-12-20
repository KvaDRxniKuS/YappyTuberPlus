import type {LinkMessage} from './linkBus';

/** Tauri emit reaches the sender too, unlike BroadcastChannel.postMessage. */
export function createLinkEndpoint(session:string,receive:(message:LinkMessage)=>void,id=crypto.randomUUID()){
 let closed=false;
 return {
  id,
  encode:(message:LinkMessage)=>({...message,endpoint:id}),
  accept:(message:unknown)=>{
   if(closed||!message||typeof message!=='object')return;
   const m=message as LinkMessage;
   if(m.endpoint!==id&&m.session===session&&typeof m.host==='string'&&typeof m.type==='string')receive(m);
  },
  close:()=>{closed=true;},
 };
}
