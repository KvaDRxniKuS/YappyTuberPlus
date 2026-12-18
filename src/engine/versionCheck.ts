import {guardFailure,RESOURCE_LIMIT} from './resourceGuard';
import {versionString,VERSION} from '../version';
import {versionSelfChecks,type SelfCheck} from './versionSelfChecks';
export type CheckStatus='running'|'passed'|'failed'|'observed'|'unavailable'|'not-checked'|'with-notes'|'cancelled';
export interface CheckResult {id:string;title:string;kind:'automatic'|'measurement'|'observation';status:CheckStatus;startedAt:string;finishedAt?:string;durationMs?:number;evidence?:unknown;error?:string;observation?:string}
export interface ObservationRequest {id:string;title:string;instructions:string}
export interface ObservationAnswer {status:'passed'|'failed'|'not-checked'|'with-notes';text:string}
export type StressRunner=(signal:AbortSignal,measure:(stage:string,signal?:AbortSignal)=>Promise<string>,progress:(stage:string)=>void,inspect?:(stage:string)=>Promise<void>,recoverySignal?:AbortSignal)=>Promise<unknown>;
export interface VersionCheckReport {schema:1;suite:'native-feedback-v1';runId:string;version:string;required:typeof VERSION;startedAt:string;finishedAt?:string;status:'running'|'completed'|'incomplete'|'completed-with-notes'|'cancelled'|'failed'|'interrupted';context:object;environment:object;results:CheckResult[];workspace?:unknown;resourceComparison?:unknown;summary?:Record<string,number>;limitations:string[]}
const errorText=(error:unknown)=>error instanceof Error?`${error.name}: ${error.message}`:String(error);
export function newVersionReport(context:object):VersionCheckReport{return {schema:1,suite:'native-feedback-v1',runId:crypto.randomUUID(),version:versionString(),required:VERSION,startedAt:new Date().toISOString(),status:'running',context,environment:{userAgent:typeof navigator==='undefined'?null:navigator.userAgent,logicalCores:typeof navigator==='undefined'?null:navigator.hardwareConcurrency},results:[],limitations:[
 'Автоматические проверки используют отдельные фикстуры, а не изменяют рабочий проект. Это встроенный smoke/regression-набор текущего кода, не весь Playwright/Cargo CI.',
 'Реальные окна и показатели измеряются на текущем проекте; исходная раскладка восстанавливается. Текст проекта и heap dumps в отчёт не включаются. Текст наблюдений может содержать введённые вами данные.',
 'Нажим планшета, DPI, графические артефакты, физические файлы/ошибки доступа и настоящий выход требуют человека. Недоступно или не проверено не означает успех.',
 'Файловые unit-проверки используют фиктивный IO. Они не доказывают успешную запись файла или корректность OS-диалогов.',
]};}
export async function runVersionCheck(options:{report:VersionCheckReport;signal:AbortSignal;context:()=>object;measure:(stage:string,signal?:AbortSignal)=>Promise<string>;recoverySignal?:AbortSignal;stress:StressRunner;observe:(request:ObservationRequest,onDraft:(text:string)=>void)=>Promise<ObservationAnswer>;update:(report:VersionCheckReport)=>void;progress:(stage:string)=>void;checks?:SelfCheck[]}){
 const report=options.report;
 const publish=()=>options.update(structuredClone(report));
 const check=()=>{if(options.signal.aborted)throw guardFailure(options.signal)??new DOMException('Проверка отменена','AbortError');};
 const step=async(id:string,title:string,kind:CheckResult['kind'],run:(item:CheckResult)=>Promise<void>,guardRecovery=false)=>{
  if(!guardRecovery)check();options.progress(title);const began=performance.now(),item:CheckResult={id,title,kind,status:'running',startedAt:new Date().toISOString()};report.results.push(item);publish();
  try{await run(item);if(item.status==='running')item.status='passed';}catch(error){item.status=options.signal.aborted&&!guardFailure(options.signal)?'cancelled':'failed';item.error=errorText(guardFailure(options.signal)??error);if(options.signal.aborted)throw error;}finally{item.finishedAt=new Date().toISOString();item.durationMs=Math.round(performance.now()-began);publish();}
 };
 const observe=async(request:ObservationRequest)=>step(request.id,request.title,'observation',async item=>{const answer=await options.observe(request,text=>{item.observation=text;publish();});check();item.status=answer.status;item.observation=answer.text;item.evidence={instructions:request.instructions};});
 publish();
 try{
  await step('runtime','Готовность запущенного движка','automatic',async item=>{const context=options.context() as {engineStatus?:string};item.evidence=context;if(context.engineStatus!=='ready'){item.status='unavailable';item.error=`Движок: ${context.engineStatus??'неизвестно'}`;}});
  for(const test of options.checks??versionSelfChecks())await step(test.id,test.title,'automatic',async item=>{item.evidence=await test.run();});
  await step('windows','Реальные окна, панели, переносы и восстановление','automatic',async item=>{
   const workspaceResult=await options.stress(options.signal,async (stage,recoverySignal)=>{
    let text='';await step(`measure-${report.results.length}`,stage,'measurement',async result=>{text=await options.measure(stage,recoverySignal);const data=JSON.parse(text.slice(text.indexOf('{')));result.evidence=data;result.status='observed';if(data.native?.status!=='measured')result.error='Нативные счётчики недоступны или недостаточно отсчётов';},!!recoverySignal&&!!guardFailure(options.signal));return text;
   },options.progress,async stage=>{
    if(stage.startsWith('Два окна:')||stage==='Перенос 2: первое окно')await observe({id:`visual-${report.results.length}`,title:`Визуальное наблюдение: ${stage}`,instructions:'Посмотрите на открытые окна: содержимое выбранных панелей, отрисовку, мерцание, зависания, неожиданное выделение или сброс состояния. Ничего не редактируйте во время измерений. Опишите увиденное. «Не проверено» не считается успехом.'});
   },options.recoverySignal);
   const {results:rawMeasurements,...workspaceDetails}=workspaceResult as {results?:{stage:string}[];[key:string]:unknown};report.workspace={...workspaceDetails,measurements:rawMeasurements?.map(result=>result.stage)};
   item.evidence=report.workspace;const result=report.workspace as {error?:string;cancelled?:boolean;restored?:boolean};if(result.error||!result.restored){item.status='failed';item.error=result.error??'Восстановление не подтверждено';}if(result.cancelled){item.status='cancelled';check();}
  });
  await observe({id:'visual-final',title:'Раскладка после проверки',instructions:'Раскладка тестовых окон уже восстановлена. Проверьте, что исходные панели, закреплённые цели и текст на месте. Укажите, остались ли лишние окна, зависание или заметная задержка. Не отмечайте сохранность текста, если вы её не смотрели.'});
  await observe({id:'native-input-files',title:'Что проверено вручную в этой сборке',instructions:'Автоматически НЕ выполнялись: планшет и давление; переносы между физическими мониторами/DPI; реальная запись Save/Save As/автосохранение и ошибки доступа; настоящий выход приложения. Если вы уже проверили это на копии проекта, перечислите действия и результаты. Иначе выберите «Не проверено»: эти пункты останутся открытыми. Не закрывайте приложение сейчас — сначала сохраните итоговый отчёт.'});
 }catch(error){if(!options.signal.aborted)report.results.push({id:'runner-error',title:'Ошибка выполнения набора',kind:'automatic',status:'failed',startedAt:new Date().toISOString(),error:errorText(error)});}
 finally{
  const guard=guardFailure(options.signal);if(guard&&!report.results.some(item=>item.kind==='observation'))report.limitations.push('Ручные визуальные наблюдения не начались: проверка остановлена предохранителем памяти. Отсутствие наблюдений не означает успех.');if(guard)report.results.push({id:'resource-guard',title:'Защитная остановка по памяти',kind:'automatic',status:'failed',startedAt:new Date().toISOString(),error:guard.message,evidence:{privateBytes:guard.privateBytes,measuredProcesses:guard.measured,totalProcesses:guard.processes,limitBytes:RESOURCE_LIMIT}});
  for(const item of report.results)if(item.status==='running')item.status=options.signal.aborted&&!guard?'cancelled':'failed';
  const measurements=report.results.filter(item=>item.kind==='measurement').map(item=>({stage:item.title,data:item.evidence as {native?:{meanCpuPercent?:number|null;peakPrivateBytes?:number|null;currentPrivateBytes?:number|null;currentMemoryCoverage?:{private:number;current:number}|null};memoryEnd?:{heapUsed?:number;heapLimit?:number};work?:{framesPerSecond?:number}}}));
  const compact=(sample:typeof measurements[number]|undefined)=>sample?{stage:sample.stage,cpuPercent:sample.data?.native?.meanCpuPercent??null,peakPrivateBytes:sample.data?.native?.peakPrivateBytes??null,currentPrivateBytes:sample.data?.native?.currentPrivateBytes??null,privateCoverage:sample.data?.native?.currentMemoryCoverage??null,heapUsed:sample.data?.memoryEnd?.heapLimit?sample.data.memoryEnd.heapUsed:null,framesPerSecond:sample.data?.work?.framesPerSecond??null}:null;
  report.resourceComparison={baseline:compact(measurements[0]),afterRestore:compact(measurements.find(item=>item.stage==='После закрытия тестовых окон')),note:'Сравнивайте одинаковые режимы/видимость. Короткие замеры и пик памяти не доказывают утечку или её устранение; недоступные метрики — null.'};
  report.finishedAt=new Date().toISOString();report.summary=report.results.reduce<Record<string,number>>((counts,item)=>{counts[item.status]=(counts[item.status]??0)+1;return counts;},{});
  const missingNative=report.results.some(item=>item.kind==='measurement'&&!!item.error);
  report.status=guard?'failed':options.signal.aborted?'cancelled':report.summary.failed?'failed':report.summary['not-checked']||report.summary.unavailable||missingNative?'incomplete':report.summary['with-notes']?'completed-with-notes':'completed';publish();
 }
 return report;
}
