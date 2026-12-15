/** Serial, coalescing writer: a slow disk write cannot overwrite a newer value. */
export function preferenceWriter(write:(value:string)=>Promise<void>,onError:(error:unknown)=>void){
 let pending:string|null=null,running=false,closed=false;
 const drain=async()=>{if(running||closed)return;running=true;try{while(!closed&&pending!==null){const value=pending;pending=null;try{await write(value);}catch(error){onError(error);}}}finally{running=false;}};
 return {put(value:string){if(closed)return;pending=value;void drain();},close(){closed=true;pending=null;}};
}
/** A pending native read must never replace settings changed since it started. */
export function preferencesForHydration(initial:string,current:string,nativeValue:string|null){
 if(current!==initial||nativeValue===null)return null;
 const parsed=JSON.parse(nativeValue);if(!parsed||typeof parsed!=='object'||Array.isArray(parsed))throw new Error('Файл настроек повреждён: ожидался объект JSON.');return parsed;
}
