import {guardFailure,RESOURCE_LIMIT,RESOURCE_LIMIT_GIB} from '../engine/resourceGuard';
import {dockId,dockLeaves,moveWorkspacePanel,rootOf,type Workspace,type PanelKind} from '../engine/workspace';
export interface StressMeasurement {stage:string;report:string}
/** Layout-only experiment: no project/history mutation. Finally always restores
 * the original layout, including on cancellation or resource guard failure.
 */
export async function runWorkspaceStress(options:{initial:Workspace;apply:(w:Workspace)=>void;flush:()=>Promise<void>;waitReady:(hosts:string[],signal:AbortSignal)=>Promise<void>;waitClosed?:(hosts:string[])=>Promise<void>;measure:(stage:string,signal?:AbortSignal)=>Promise<string>;signal:AbortSignal;recoverySignal?:AbortSignal;progress:(stage:string)=>void;inspect?:(stage:string)=>Promise<void>}){
 const {initial,signal}=options;
 if(initial.panels.some(p=>p.window==='open'))throw new Error('Перед синтетическим тестом верните или закройте дочерние окна.');
 const backup=structuredClone(initial),results:StressMeasurement[]=[];
 const check=()=>{if(signal.aborted)throw new DOMException('Тест отменён','AbortError');};
 const sample=async(stage:string)=>{check();options.progress(stage);const report=await options.measure(stage);results.push({stage,report});const data=JSON.parse(report.slice(report.indexOf('{')));if((data.native?.peakPrivateBytes??0)>RESOURCE_LIMIT)throw new Error(`Защитная остановка: private commit дерева процессов превысил ${RESOURCE_LIMIT_GIB} ГиБ.`);await options.inspect?.(stage);check();};
 const addHost=(w:Workspace)=>{
  const host=dockId(),kinds:PanelKind[]=['scene','modules','object','states'],panels=kinds.map(kind=>({id:dockId(),kind,binding:'auto',host,window:'open' as const}));
  return {host,workspace:{...w,panels:[...w.panels,...panels],detached:{...w.detached,[host]:{id:dockId(),type:'tabs' as const,tabs:panels.map(p=>p.id),active:panels[0].id}}}};
 };
 let failure:string|null=null,closeError:string|null=null,recoveryError:string|null=null,closeConfirmed:boolean|null=null;const testHosts:string[]=[];
 try{
  await options.flush();await sample('Редактор: исходный уровень');
  const first=addHost(backup);testHosts.push(first.host);options.apply(first.workspace);await options.waitReady([first.host],signal);await sample('Одно дочернее окно');
  const second=addHost(first.workspace);testHosts.push(second.host);options.apply(second.workspace);await options.waitReady([first.host,second.host],signal);await sample('Два дочерних окна');
  // Exercise each panel family without mutating the model or running callbacks.
  for(const kind of ['modules','object','states','scene'] as PanelKind[]){
   check();const detached={...second.workspace.detached};for(const host of [first.host,second.host]){const root=detached[host];if(root?.type==='tabs')detached[host]={...root,active:second.workspace.panels.find(p=>p.host===host&&p.kind===kind)!.id};}
   options.apply({...second.workspace,detached});await sample(`Два окна: ${kind}`);
  }
  let transferred=second.workspace;
  const panel=transferred.panels.find(p=>p.host===first.host&&p.kind==='object')!;
  for(let cycle=1;cycle<=2;cycle++){
   for(const destination of [null,second.host,first.host]){
    check();await options.flush();
    transferred=moveWorkspacePanel(transferred,panel.id,destination,dockLeaves(rootOf(transferred,destination))[0]?.id??null,'center');
    options.apply(transferred);await options.waitReady([first.host,second.host],signal);
    await sample(`Перенос ${cycle}: ${destination===null?'редактор':destination===second.host?'второе окно':'первое окно'}`);
   }
  }
 }catch(error){failure=error instanceof Error?error.message:String(error);}
 finally{options.progress('Восстановление раскладки');try{await options.flush();}catch(error){failure??=String(error);}options.apply(backup);if(options.waitClosed)try{await options.waitClosed(testHosts);closeConfirmed=true;}catch(error){closeConfirmed=false;closeError=error instanceof Error?error.message:String(error);failure??=closeError;}}
 // Even a guard stop needs an after-restore measurement: otherwise the report
 // cannot show whether closing synthetic hosts changed resource usage. Preserve
 // the original failure and never continue the experiment or ignore cancellation.
 if(!signal.aborted&&closeConfirmed!==false)try{await sample('После закрытия тестовых окон');}catch(error){failure??=error instanceof Error?error.message:String(error);}
 else if(guardFailure(signal)&&closeConfirmed===true&&options.recoverySignal&&!options.recoverySignal.aborted){
  // A short bounded probe only after actual closure; the user can still cancel.
  const probe=new AbortController(),cancel=()=>probe.abort();options.recoverySignal.addEventListener('abort',cancel,{once:true});
  const timeout=setTimeout(cancel,5000),stage='После закрытия тестовых окон';
  try{options.progress(stage);const cancelled=new Promise<never>((_,reject)=>probe.signal.addEventListener('abort',()=>reject(new DOMException('Контрольный замер отменён или истёк','AbortError')),{once:true}));const report=await Promise.race([cancelled,Promise.resolve().then(()=>options.measure(stage,probe.signal))]);results.push({stage,report});}
  catch(error){recoveryError=`Контрольный замер после закрытия не выполнен: ${error instanceof Error?error.message:String(error)}`;}
  finally{clearTimeout(timeout);options.recoverySignal.removeEventListener('abort',cancel);}
 }
 return {version:1,cancelled:signal.aborted,error:failure,closeConfirmed,closeError,recoveryError,results,restored:true,baselineLeaves:dockLeaves(backup.root).length};
}
