/** Project-owned assistant data. The application owns execution, not the model. */
export interface AssistantMessage {id:string;role:'user'|'assistant';text:string;at:string}
export interface AssistantChat {id:string;title:string;messages:AssistantMessage[]}
export type AssistantTaskStatus='queued'|'running'|'paused'|'completed'|'cancelled'|'failed';
export interface AssistantStep {id:string;text:string;status:'pending'|'running'|'done'|'blocked'}
export interface AssistantTask {id:string;chatId:string;request:string;status:AssistantTaskStatus;steps:AssistantStep[];createdAt:string}
export interface AssistantEvent {id:string;taskId:string|null;chatId:string|null;text:string;at:string}
export interface AssistantProject {version:1;chats:AssistantChat[];tasks:AssistantTask[];changelog:AssistantEvent[];events:AssistantEvent[]}

export const emptyAssistantProject=():AssistantProject=>({version:1,chats:[],tasks:[],changelog:[],events:[]});
const record=(x:unknown):x is Record<string,unknown>=>!!x&&typeof x==='object'&&!Array.isArray(x);
const str=(x:unknown):x is string=>typeof x==='string';
const oneOf=(x:unknown,values:readonly string[])=>typeof x==='string'&&values.includes(x);
const message=(x:unknown)=>record(x)&&str(x.id)&&str(x.text)&&str(x.at)&&oneOf(x.role,['user','assistant']);
const chat=(x:unknown)=>record(x)&&str(x.id)&&str(x.title)&&Array.isArray(x.messages)&&x.messages.every(message);
const step=(x:unknown)=>record(x)&&str(x.id)&&str(x.text)&&oneOf(x.status,['pending','running','done','blocked']);
const task=(x:unknown)=>record(x)&&str(x.id)&&str(x.chatId)&&str(x.request)&&str(x.createdAt)&&oneOf(x.status,['queued','running','paused','completed','cancelled','failed'])&&Array.isArray(x.steps)&&x.steps.every(step);
const event=(x:unknown)=>record(x)&&str(x.id)&&(x.taskId===null||str(x.taskId))&&(x.chatId===null||str(x.chatId))&&str(x.text)&&str(x.at);
/** Never normalize/truncate a foreign or malformed payload into a writable empty state. */
export function readAssistantProject(raw:unknown):{kind:'empty'}|{kind:'ready';value:AssistantProject}|{kind:'unsupported'}{
 if(raw===undefined)return {kind:'empty'};
 if(!record(raw)||raw.version!==1||!Array.isArray(raw.chats)||!raw.chats.every(chat)||!Array.isArray(raw.tasks)||!raw.tasks.every(task)||!Array.isArray(raw.changelog)||!raw.changelog.every(event)||!Array.isArray(raw.events)||!raw.events.every(event))return {kind:'unsupported'};
 return {kind:'ready',value:raw as unknown as AssistantProject};
}
/** An interrupted run is not resumed by opening the project. */
export function pauseAssistantOnOpen(value:AssistantProject):AssistantProject{
 return {...value,tasks:value.tasks.map(task=>task.status==='running'?{...task,status:'paused',steps:task.steps.map(step=>step.status==='running'?{...step,status:'blocked'}:step)}:task)};
}
