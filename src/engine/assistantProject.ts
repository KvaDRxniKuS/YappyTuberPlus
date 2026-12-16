/** Project-owned assistant data. The application owns execution, not the model. */
export interface AssistantMessage {id:string;role:'user'|'assistant';text:string;at:string}
export interface AssistantChat {id:string;title:string;messages:AssistantMessage[]}
export type AssistantTaskStatus='queued'|'running'|'paused'|'completed'|'cancelled'|'failed';
export interface AssistantStep {id:string;text:string;status:'pending'|'running'|'done'|'blocked'}
export interface AssistantTask {id:string;chatId:string;request:string;status:AssistantTaskStatus;steps:AssistantStep[];createdAt:string}
export interface AssistantEvent {id:string;taskId:string|null;chatId:string|null;text:string;at:string}
export interface AssistantProject {version:1;queuePaused:boolean;chats:AssistantChat[];tasks:AssistantTask[];changelog:AssistantEvent[];events:AssistantEvent[]}

export const emptyAssistantProject=():AssistantProject=>({version:1,queuePaused:false,chats:[],tasks:[],changelog:[],events:[]});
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
 if(!record(raw)||raw.version!==1||typeof raw.queuePaused!=='boolean'||!Array.isArray(raw.chats)||!raw.chats.every(chat)||!Array.isArray(raw.tasks)||!raw.tasks.every(task)||!Array.isArray(raw.changelog)||!raw.changelog.every(event)||!Array.isArray(raw.events)||!raw.events.every(event))return {kind:'unsupported'};
 const data=raw as unknown as AssistantProject;
 const unique=(ids:string[])=>ids.every(Boolean)&&new Set(ids).size===ids.length;
 if(!unique(data.chats.map(chat=>chat.id))||!unique(data.tasks.map(task=>task.id))||data.tasks.filter(task=>task.status==='running').length>1||data.chats.some(chat=>!unique(chat.messages.map(message=>message.id)))||data.tasks.some(task=>!unique(task.steps.map(step=>step.id)))||!unique(data.events.map(event=>event.id))||!unique(data.changelog.map(event=>event.id)))return {kind:'unsupported'};
 return {kind:'ready',value:data};
}
/** An interrupted run is not resumed by opening the project. */
export function pauseAssistantOnOpen(value:AssistantProject):AssistantProject{
 const hasPending=value.tasks.some(task=>['queued','running','paused'].includes(task.status));
 return {...value,queuePaused:value.queuePaused||hasPending,tasks:value.tasks.map(task=>task.status==='running'?{...task,status:'paused',steps:task.steps.map(step=>step.status==='running'?{...step,status:'blocked'}:step)}:task)};
}

/** These operations are pure; only the main project owner may persist transitions. */
export function enqueueAssistantTask(value:AssistantProject,task:AssistantTask):AssistantProject{
 if(task.status!=='queued'||value.tasks.some(item=>item.id===task.id)||!value.chats.some(chat=>chat.id===task.chatId))throw new Error('Невозможно добавить задачу: неверный чат, статус или идентификатор.');
 return {...value,tasks:[...value.tasks,task]};
}
export function cancelAssistantTask(value:AssistantProject,id:string):AssistantProject{
 const item=value.tasks.find(task=>task.id===id);if(!item||!['queued','paused'].includes(item.status))throw new Error('Можно отменить только ожидающую или приостановленную задачу.');
 return {...value,tasks:value.tasks.map(task=>task.id===id?{...task,status:'cancelled'}:task)};
}
export function startNextAssistantTask(value:AssistantProject):AssistantProject{
 if(value.queuePaused||value.tasks.some(task=>task.status==='running'))return value;
 const next=value.tasks.find(task=>task.status==='queued');if(!next)return value;
 return {...value,tasks:value.tasks.map(task=>task.id===next.id?{...task,status:'running'}:task)};
}
export function finishAssistantTask(value:AssistantProject,id:string,status:'completed'|'failed'|'paused'):AssistantProject{
 if(!value.tasks.some(task=>task.id===id&&task.status==='running'))throw new Error('Эта задача не выполняется.');
 return {...value,tasks:value.tasks.map(task=>task.id===id?{...task,status}:task)};
}
/** Explicit approval is required after opening; paused task resumes ahead of the queue. */
export function resumeAssistantQueue(value:AssistantProject):AssistantProject{
 if(value.tasks.some(task=>task.status==='running'))throw new Error('Задача уже выполняется.');
 const paused=value.tasks.find(task=>task.status==='paused');
 if(!paused)return {...value,queuePaused:false};
 const tasks=value.tasks.filter(task=>task!==paused),first=tasks.findIndex(task=>task.status==='queued');
 tasks.splice(first<0?tasks.length:first,0,{...paused,status:'queued'});
 return {...value,queuePaused:false,tasks};
}

/** Chats live inside the project; removing one never removes tasks or audit records. */
export function createAssistantChat(value:AssistantProject,chat:AssistantChat):AssistantProject{
 if(!chat.id||!chat.title.trim()||chat.messages.length||value.chats.some(item=>item.id===chat.id))throw new Error('Невозможно создать чат: неверное имя или идентификатор.');
 return {...value,chats:[...value.chats,{...chat,title:chat.title.trim()}]};
}
export function renameAssistantChat(value:AssistantProject,id:string,title:string):AssistantProject{
 title=title.trim();if(!title||!value.chats.some(chat=>chat.id===id))throw new Error('Укажите имя существующего чата.');
 return {...value,chats:value.chats.map(chat=>chat.id===id?{...chat,title}:chat)};
}
export function deleteAssistantChat(value:AssistantProject,id:string):AssistantProject{
 if(!value.chats.some(chat=>chat.id===id))throw new Error('Чат не найден.');
 if(value.tasks.some(task=>task.chatId===id&&['running','queued','paused'].includes(task.status)))throw new Error('Сначала завершите или отмените связанные активные и ожидающие задачи.');
 return {...value,chats:value.chats.filter(chat=>chat.id!==id)};
}
export function appendAssistantMessage(value:AssistantProject,chatId:string,message:AssistantMessage):AssistantProject{
 const chat=value.chats.find(item=>item.id===chatId);
 if(!chat||!message.id||!message.text.trim()||!message.at||!['user','assistant'].includes(message.role)||chat.messages.some(item=>item.id===message.id))throw new Error('Не удалось добавить сообщение в чат.');
 return {...value,chats:value.chats.map(item=>item.id===chatId?{...item,messages:[...item.messages,message]}:item)};
}
