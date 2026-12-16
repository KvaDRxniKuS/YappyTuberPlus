import {test,expect} from '@playwright/test';
import {createEmptyPreset} from '../../src/data/demoPreset';
import {emptyAssistantProject,pauseAssistantOnOpen,readAssistantProject,enqueueAssistantTask,cancelAssistantTask,startNextAssistantTask,finishAssistantTask,resumeAssistantQueue,createAssistantChat,renameAssistantChat,deleteAssistantChat,appendAssistantMessage,type AssistantProject} from '../../src/engine/assistantProject';
import {parsePreset,presetFileContents,stampPreset} from '../../src/engine/presetFile';
import {PRESET_FORMAT} from '../../src/version';

test('legacy presets open without inventing assistant data',()=>{
 const preset=parsePreset(JSON.stringify({...createEmptyPreset(),version:8}));
 expect(preset.version).toBe(PRESET_FORMAT);expect(Object.hasOwn(preset,'assistant')).toBe(false);expect(readAssistantProject(preset.assistant)).toEqual({kind:'empty'});
});

test('assistant project survives normalization, file export and reload',async()=>{
 const assistant:AssistantProject={version:1,queuePaused:false,chats:[{id:'c1',title:'Риг',messages:[{id:'m1',role:'user',text:'Обсуждаем',at:'2026-01-01'}]}],tasks:[{id:'t1',chatId:'c1',request:'План',status:'paused',createdAt:'2026-01-01',steps:[{id:'s1',text:'Исследовать',status:'done'}]}],changelog:[{id:'e1',taskId:'t1',chatId:'c1',text:'Изменено',at:'2026-01-01'}],events:[]};
 const preset={...createEmptyPreset(),assistant};const normalized=parsePreset(JSON.stringify(preset));const resumed={...assistant,queuePaused:true};expect(readAssistantProject(normalized.assistant)).toEqual({kind:'ready',value:resumed});
 const exported=await presetFileContents(normalized);expect(parsePreset(exported.text).assistant).toEqual(resumed);expect(stampPreset(normalized).assistant).toEqual(resumed);
});

test('unknown or malformed assistant versions are never normalized into writable empty data',()=>{
 for(const assistant of [{version:2,chats:[{future:'сохранить'}],newField:[1,2]}, {version:1,chats:[],tasks:[{unexpected:true}],events:[],changelog:[]}, null]){
  const loaded=parsePreset(JSON.stringify({...createEmptyPreset(),assistant}));expect(readAssistantProject(loaded.assistant)).toEqual({kind:'unsupported'});expect(JSON.parse(JSON.stringify(stampPreset(loaded))).assistant).toEqual(assistant);
 }
});

test('recovery pauses running work without removing queued work or completed actions',()=>{
 const source:AssistantProject={...emptyAssistantProject(),tasks:[{id:'a',chatId:'c',request:'Работа',status:'running',createdAt:'now',steps:[{id:'1',text:'Готово',status:'done'},{id:'2',text:'Текущий',status:'running'}]},{id:'b',chatId:'d',request:'Следующая',status:'queued',createdAt:'now',steps:[]}]};
 const restored=pauseAssistantOnOpen(source);expect(restored.tasks.map(t=>t.status)).toEqual(['paused','queued']);expect(restored.tasks[0].steps.map(s=>s.status)).toEqual(['done','blocked']);expect(source.tasks[0].status).toBe('running');
});


test('queue is single-runner, ordered and requires explicit resume after open',()=>{
 let value:AssistantProject={...emptyAssistantProject(),chats:[{id:'c',title:'Чат',messages:[]}]};
 const task=(id:string)=>({id,chatId:'c',request:id,status:'queued' as const,createdAt:'now',steps:[]});
 value=enqueueAssistantTask(value,task('a'));value=enqueueAssistantTask(value,task('b'));expect(()=>enqueueAssistantTask(value,task('a'))).toThrow();
 value=startNextAssistantTask(value);expect(value.tasks.map(t=>t.status)).toEqual(['running','queued']);expect(startNextAssistantTask(value)).toBe(value);value=pauseAssistantOnOpen(value);expect(value.queuePaused).toBe(true);expect(startNextAssistantTask(value)).toBe(value);
 value=resumeAssistantQueue(value);value=startNextAssistantTask(value);expect(value.tasks.map(t=>t.status)).toEqual(['running','queued']);value=finishAssistantTask(value,'a','completed');value=startNextAssistantTask(value);expect(value.tasks.map(t=>t.status)).toEqual(['completed','running']);expect(()=>cancelAssistantTask(value,'b')).toThrow();
});

test('queued tasks may be cancelled independently and never start afterwards',()=>{
 let value:AssistantProject={...emptyAssistantProject(),chats:[{id:'c',title:'Чат',messages:[]}]};
 value=enqueueAssistantTask(value,{id:'a',chatId:'c',request:'a',status:'queued',createdAt:'now',steps:[]});value=enqueueAssistantTask(value,{id:'b',chatId:'c',request:'b',status:'queued',createdAt:'now',steps:[]});value=cancelAssistantTask(value,'a');value=startNextAssistantTask(value);expect(value.tasks.map(t=>t.status)).toEqual(['cancelled','running']);
});


test('ambiguous saved queues are rejected rather than overwritten',()=>{
 const task={id:'a',chatId:'c',request:'q',status:'running',createdAt:'now',steps:[]};
 const invalid={...emptyAssistantProject(),tasks:[task,{...task,id:'b'}]};
 expect(readAssistantProject(invalid)).toEqual({kind:'unsupported'});
 const duplicate={...emptyAssistantProject(),chats:[{id:'x',title:'a',messages:[]},{id:'x',title:'b',messages:[]}]};expect(readAssistantProject(duplicate)).toEqual({kind:'unsupported'});
});

test('resuming interrupted work precedes previously queued work',()=>{
 let data:AssistantProject={...emptyAssistantProject(),queuePaused:true,tasks:[{id:'b',chatId:'c',request:'queued',status:'queued',createdAt:'now',steps:[]},{id:'a',chatId:'c',request:'paused',status:'paused',createdAt:'earlier',steps:[]}]};data=startNextAssistantTask(resumeAssistantQueue(data));expect(data.tasks.find(t=>t.status==='running')?.id).toBe('a');
});


test('multiple project chats keep independent history and deletion preserves completed records',()=>{
 let data=emptyAssistantProject();data=createAssistantChat(data,{id:'one',title:'  Риг  ',messages:[]});data=createAssistantChat(data,{id:'two',title:'Вид',messages:[]});data=appendAssistantMessage(data,'one',{id:'m',text:'Привет',role:'user',at:'now'});data=renameAssistantChat(data,'two',' Раскладка ');
 expect(data.chats.map(c=>[c.title,c.messages.length])).toEqual([['Риг',1],['Раскладка',0]]);expect(()=>appendAssistantMessage(data,'one',{id:'m',text:'Дубль',role:'user',at:'now'})).toThrow();
 data={...data,tasks:[{id:'task',chatId:'one',request:'Риг',status:'completed',createdAt:'now',steps:[]}],changelog:[{id:'change',chatId:'one',taskId:'task',text:'Изменено',at:'now'}]};data=deleteAssistantChat(data,'one');expect(data.tasks).toHaveLength(1);expect(data.changelog).toHaveLength(1);expect(data.chats.map(c=>c.id)).toEqual(['two']);
});

test('cannot delete a chat while its task is running, paused or queued',()=>{
 for(const status of ['queued','running','paused'] as const){const data:AssistantProject={...emptyAssistantProject(),chats:[{id:'c',title:'Риг',messages:[]}],tasks:[{id:'t',chatId:'c',request:'работа',status,createdAt:'now',steps:[]}]};expect(()=>deleteAssistantChat(data,'c')).toThrow();}
});


test('opening a project pauses pending work without blocking a brand-new empty queue',()=>{
 const initial=emptyAssistantProject();expect((parsePreset(JSON.stringify({...createEmptyPreset(),assistant:initial})).assistant as AssistantProject).queuePaused).toBe(false);
 const queued={...initial,chats:[{id:'c',title:'Чат',messages:[]}],tasks:[{id:'a',chatId:'c',request:'Работа',status:'queued',createdAt:'now',steps:[]}]};
 const opened=readAssistantProject(parsePreset(JSON.stringify({...createEmptyPreset(),assistant:queued})).assistant);expect(opened.kind).toBe('ready');if(opened.kind==='ready'){expect(opened.value.queuePaused).toBe(true);expect(startNextAssistantTask(opened.value)).toBe(opened.value);}
});
