import {nativePerformanceSnapshot,nativeProbeAvailable,type NativeSnapshot} from './nativePerformance';
export const RESOURCE_LIMIT_GIB=8;
export const RESOURCE_LIMIT=RESOURCE_LIMIT_GIB*1024**3;
export class ResourceGuardError extends Error {constructor(readonly privateBytes:number,readonly measured:number,readonly processes:number){super(`Защитная остановка: private commit дерева процессов превысил ${RESOURCE_LIMIT_GIB} ГиБ (${Math.round(privateBytes/1024**2)} МиБ; покрытие ${measured}/${processes}).`);this.name='ResourceGuardError';}}
/** Best-effort sampled safety, not an OS memory limit. At most one IPC in flight. */
export function startResourceGuard(controller:AbortController,onUnavailable:(reason:string)=>void,probe:()=>Promise<NativeSnapshot>=nativePerformanceSnapshot,available=nativeProbeAvailable(),interval=1000){
 if(!available){onUnavailable('Предохранитель private commit недоступен в браузере.');return ()=>{};}
 let running=false,stopped=false,reported=false;
 const sample=async()=>{if(stopped||running||controller.signal.aborted)return;running=true;try{const data=await probe();if(stopped||controller.signal.aborted)return;const processes=data.processes??[],known=processes.filter(p=>typeof p.privateBytes==='number'&&Number.isFinite(p.privateBytes)&&p.privateBytes>=0);if(!known.length){if(!reported){reported=true;onUnavailable('Предохранитель: private commit недоступен.');}return;}if(known.length<processes.length&&!reported){reported=true;onUnavailable(`Предохранитель: private commit доступен не для всех процессов (${known.length}/${processes.length}); рост в недоступных процессах может остаться незамеченным.`);}const bytes=known.reduce((sum,p)=>sum+p.privateBytes!,0);if(bytes>RESOURCE_LIMIT)controller.abort(new ResourceGuardError(bytes,known.length,processes.length));}catch{if(!stopped&&!reported){reported=true;onUnavailable('Предохранитель: не удалось получить нативные показатели.');}}finally{running=false;}};
 void sample();const timer=setInterval(()=>void sample(),interval);return()=>{stopped=true;clearInterval(timer);};
}
export function guardFailure(signal:AbortSignal):ResourceGuardError|null{return signal.reason instanceof ResourceGuardError?signal.reason:null;}
