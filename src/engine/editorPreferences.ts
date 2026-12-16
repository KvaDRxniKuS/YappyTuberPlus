import {modelEndpoint} from './assistantProtocol';
export const MOTION_TYPES={tabSwitch:'Переключение вкладок',indicator:'Подсветка вкладок',tabMove:'Перестановка вкладок',suggest:'Предпросмотр встраивания',panelMove:'Перестройка панелей',scroll:'Прокрутка списков',dialog:'Диалоги и меню'} as const;
export type MotionType=keyof typeof MOTION_TYPES;
export type MotionCurve='linear'|'in'|'out'|'in-out';
export interface MotionPreference {enabled:boolean;ms:number;curve:MotionCurve;power:2|3|4|5}
export function motionProgress(t:number,curve:MotionCurve,power:number){t=Math.max(0,Math.min(1,t));if(curve==='linear')return t;if(curve==='in')return t**power;if(curve==='out')return 1-(1-t)**power;return t<.5?(2*t)**power/2:1-(2*(1-t))**power/2;}
/** Piecewise linear CSS approximation of the same power function as scrolling. */
export function motionEasing(curve:MotionCurve,power:number){return curve==='linear'?'linear':`linear(${Array.from({length:33},(_,i)=>motionProgress(i/32,curve,power).toFixed(6)).join(', ')})`; }
export const AUTOSAVE_MINUTES=[1,3,5,10,15,30,60] as const;
export interface AssistantConnectionPreference {address:string;port:number;model:string}
export const DEFAULT_ASSISTANT_CONNECTION:AssistantConnectionPreference={address:'127.0.0.1',port:1234,model:''};
export function readAssistantConnection(raw:unknown):AssistantConnectionPreference {
 if(!raw||typeof raw!=='object')return {...DEFAULT_ASSISTANT_CONNECTION};const v=raw as Partial<AssistantConnectionPreference>;
 const address=typeof v.address==='string'&&v.address.length<=512?v.address:DEFAULT_ASSISTANT_CONNECTION.address,port=typeof v.port==='number'?v.port:DEFAULT_ASSISTANT_CONNECTION.port;
 try{modelEndpoint(address,port);return {address,port,model:typeof v.model==='string'?v.model.slice(0,512):''};}catch{return {...DEFAULT_ASSISTANT_CONNECTION};}
}
export interface EditorPreferences {assistantConnection:AssistantConnectionPreference;tabTransition:'fading'|'swipe';animations:boolean;animationMs:number;autosave:boolean;autosaveMinutes:number;warnUnsaved:boolean;motion:Record<MotionType,MotionPreference>}
const motionDefaults=(ms=180)=>Object.fromEntries(Object.keys(MOTION_TYPES).map(key=>[key,{enabled:true,ms,curve:'in-out',power:3}])) as Record<MotionType,MotionPreference>;
export const DEFAULT_EDITOR_PREFERENCES:EditorPreferences={assistantConnection:{...DEFAULT_ASSISTANT_CONNECTION},tabTransition:'fading',animations:true,animationMs:180,autosave:true,autosaveMinutes:5,warnUnsaved:true,motion:motionDefaults()};
export function readEditorPreferences(raw:unknown):EditorPreferences{
 const v=(raw&&typeof raw==='object'?raw:{}) as Partial<EditorPreferences>;
 const duration=typeof v.animationMs==='number'&&Number.isFinite(v.animationMs)?Math.max(50,Math.min(500,v.animationMs)):180;
 const motion=motionDefaults(duration);for(const key of Object.keys(MOTION_TYPES) as MotionType[]){const raw=v.motion?.[key];if(raw&&typeof raw==='object')motion[key]={enabled:typeof raw.enabled==='boolean'?raw.enabled:true,ms:typeof raw.ms==='number'&&Number.isFinite(raw.ms)?Math.max(0,Math.min(2000,raw.ms)):duration,curve:['linear','in','out','in-out'].includes(raw.curve)?raw.curve:'in-out',power:([2,3,4,5].includes(raw.power)?raw.power:3) as 2|3|4|5};}
 return {assistantConnection:readAssistantConnection(v.assistantConnection),motion,tabTransition:v.tabTransition==='swipe'?'swipe':'fading',animations:typeof v.animations==='boolean'?v.animations:true,animationMs:typeof v.animationMs==='number'&&Number.isFinite(v.animationMs)?Math.max(50,Math.min(500,v.animationMs)):180,autosave:typeof v.autosave==='boolean'?v.autosave:true,autosaveMinutes:AUTOSAVE_MINUTES.includes(v.autosaveMinutes as any)?v.autosaveMinutes!:5,warnUnsaved:typeof v.warnUnsaved==='boolean'?v.warnUnsaved:true};
}
