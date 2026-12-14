/** Destroy is idempotent even when the OS/user wins a race with owner cleanup. */
export function idempotentWindowClose(destroy:()=>Promise<void>,exists:()=>Promise<boolean>){
 let closed=false,pending:Promise<void>|null=null;
 return ()=>{
  if(closed)return Promise.resolve();
  if(pending)return pending;
  pending=(async()=>{try{await destroy();closed=true;}catch(error){if(!await exists()){closed=true;return;}throw error;}finally{pending=null;}})();
  return pending;
 };
}
