import {forwardRef,useEffect,useImperativeHandle,useRef,useState} from 'react';
import {Plus,Trash2} from 'lucide-react';
import {modelEndpoint,type ModelInfo} from '../engine/assistantProtocol';
import type {AssistantConnectionPreference} from '../engine/editorPreferences';
import type {AssistantProject} from '../engine/assistantProject';
export type AssistantChatAction={type:'create';id:string;title:string}|{type:'rename';id:string;title:string}|{type:'delete';id:string}|{type:'cancel-task';id:string};
/** Keep a local draft across delayed linked-window acknowledgements. Flush it
 * on blur/transfer, and never replace a newer draft with an old snapshot. */
const ChatName=forwardRef<{flush:()=>Promise<void>},{id:string;title:string;onRename:(id:string,title:string)=>void|Promise<void>;onError:(error:unknown)=>void}>(function ChatName({id,title,onRename,onError},ref){
 const [draft,setDraft]=useState(title),input=useRef<HTMLInputElement>(null),timer=useRef<ReturnType<typeof setTimeout>|undefined>(undefined),draftRef=useRef(title),last=useRef(title),dirty=useRef(false),chain=useRef<Promise<void>>(Promise.resolve()),busy=useRef(false),rename=useRef(onRename),report=useRef(onError);
 rename.current=onRename;report.current=onError;
 const flush=()=>{
  clearTimeout(timer.current);timer.current=undefined;
  const value=draftRef.current.trim();
  if(!value){dirty.current=false;draftRef.current=last.current;setDraft(last.current);return chain.current;}
  if(!dirty.current||value===last.current){dirty.current=false;return chain.current;}
  dirty.current=false;const previous=last.current;last.current=value;
  const run=()=>{try{return Promise.resolve(rename.current(id,value));}catch(error){return Promise.reject(error);}};
  const operation=busy.current?chain.current.then(run):run();busy.current=true;
  const settled=operation.catch(error=>{if(last.current===value)last.current=previous;dirty.current=true;report.current(error);});chain.current=settled;
  void settled.then(()=>{if(chain.current===settled)busy.current=false;});return settled;
 };
 const flushRef=useRef(flush);flushRef.current=flush;useImperativeHandle(ref,()=>({flush:()=>flushRef.current()}),[]);
 useEffect(()=>{const sync=()=>flushRef.current();window.addEventListener('yappy-flush-editors',sync);return()=>{window.removeEventListener('yappy-flush-editors',sync);sync();};},[]);
 useEffect(()=>{if(!dirty.current&&document.activeElement!==input.current){last.current=title;draftRef.current=title;setDraft(title);}},[title]);
 return <label>Имя <input ref={input} aria-label="Имя чата" value={draft} onChange={e=>{const value=e.target.value;draftRef.current=value;setDraft(value);dirty.current=true;clearTimeout(timer.current);timer.current=setTimeout(()=>flushRef.current(),400);}} onBlur={()=>{void flush();}} onKeyDown={e=>{if(e.key==='Enter')e.currentTarget.blur();}}/></label>;
});
/** The project owner holds the data. Views contain presentation state only. */
export function AssistantPanel({data,unsupported,onAction,connection,onConfigure,onDiscover}:{data:AssistantProject|null;unsupported:boolean;onAction:(action:AssistantChatAction)=>void|Promise<void>;connection:AssistantConnectionPreference;onConfigure:(connection:AssistantConnectionPreference)=>void|Promise<void>;onDiscover:()=>Promise<ModelInfo[]>}){
 const [selected,setSelected]=useState(''),[error,setError]=useState(''),[section,setSection]=useState<'chat'|'roadmap'|'log'|'connection'>('chat');
 const nameRef=useRef<{flush:()=>Promise<void>}>(null);
 const chats=data?.chats??[],current=chats.find(chat=>chat.id===selected)??chats[0];
 const act=async(action:AssistantChatAction)=>{try{await onAction(action);setError('');if(action.type==='create')setSelected(action.id);if(action.type==='delete')setSelected('');}catch(e){setError(String(e));}};
 const statuses={queued:'В очереди',running:'Выполняется',paused:'Приостановлена',completed:'Завершена',cancelled:'Отменена',failed:'Ошибка'} as const;
 const stepStatuses={pending:'Ожидает',running:'Выполняется',done:'Готово',blocked:'Остановлен'} as const;
 const nextTitle=()=>{const names=new Set(chats.map(chat=>chat.title));let n=1;while(names.has(n===1?'Новый чат':`Новый чат ${n}`))n++;return n===1?'Новый чат':`Новый чат ${n}`;};
 if(unsupported)return <div className="assistant-panel" role="alert">Данные ассистента имеют неизвестную версию или повреждены. Они сохранены в проекте без изменений; редактирование отключено.</div>;
 return <div className="assistant-panel"><header><strong>Ассистент</strong><span>Сервер и список моделей — в разделе подключения</span></header>
  <nav aria-label="Разделы ассистента"><button aria-pressed={section==='chat'} onClick={()=>setSection('chat')}>Чаты</button><button aria-pressed={section==='roadmap'} onClick={()=>setSection('roadmap')}>Роадмап</button><button aria-pressed={section==='log'} onClick={()=>setSection('log')}>Чейнджлог и журнал</button><button aria-pressed={section==='connection'} onClick={()=>setSection('connection')}>Подключение</button></nav>
  {error&&<p role="alert">{error}</p>}
  {section==='chat'?<><div className="assistant-chats"><label>Чат <select aria-label="Чат ассистента" value={current?.id??''} onChange={e=>setSelected(e.target.value)}>{!current&&<option value="">Нет чатов</option>}{chats.map(chat=><option key={chat.id} value={chat.id}>{chat.title}</option>)}</select></label>
   <button className="icon-button" onMouseDown={e=>e.preventDefault()} aria-label="Создать чат" title="Создать чат" onClick={()=>{void (async()=>{await nameRef.current?.flush();await act({type:'create',id:crypto.randomUUID(),title:nextTitle()});})();}}><Plus size={16}/></button>
   <button className="icon-button" onMouseDown={e=>e.preventDefault()} aria-label="Удалить чат" title="Удалить чат" disabled={!current} onClick={()=>{if(current&&window.confirm(`Удалить чат «${current.title}»? Задачи и чейнджлог сохранятся.`))void (async()=>{await nameRef.current?.flush();await act({type:'delete',id:current.id});})();}}><Trash2 size={16}/></button>
   {current&&<ChatName ref={nameRef} key={current.id} id={current.id} title={current.title} onRename={(id,title)=>onAction({type:'rename',id,title})} onError={e=>setError(String(e))}/>}
   </div>
   <div className="assistant-history" aria-label="История чата">{!current&&<p>Создайте чат, чтобы начать работу с ассистентом.</p>}{current?.messages.map(message=><article key={message.id}><b>{message.role==='user'?'Вы':'Ассистент'}</b><p>{message.text}</p></article>)}{current&&!current.messages.length&&<p>В этом чате пока нет сообщений.</p>}</div><p>Отправка сообщений и выполнение задач ещё не реализованы.</p></>:section==='roadmap'?<div className="assistant-history">{data?.queuePaused&&<p role="status">Очередь приостановлена после открытия проекта. Возобновление станет доступно после реализации исполнителя.</p>}{!data?.tasks.length&&<p>Задач пока нет.</p>}{data?.tasks.map(task=><section key={task.id} aria-label={`Задача: ${task.request}`}><b>{task.request}</b> · {statuses[task.status]}{['queued','paused'].includes(task.status)&&<button type="button" onClick={()=>void act({type:'cancel-task',id:task.id})}>Отменить задачу</button>}<ol>{task.steps.map(step=><li key={step.id}>{step.text} — {stepStatuses[step.status]}</li>)}</ol></section>)}</div>:section==='connection'?<AssistantConnectionSettings value={connection} onConfigure={onConfigure} onDiscover={onDiscover}/>:<div className="assistant-history"><h3>Чейнджлог</h3>{data?.changelog.map(item=><p key={item.id}>{item.text}</p>)}<h3>Журнал действий</h3>{data?.events.map(item=><p key={item.id}>{item.text}</p>)}</div>}
 </div>;
}

function AssistantConnectionSettings({value,onConfigure,onDiscover}:{value:AssistantConnectionPreference;onConfigure:(next:AssistantConnectionPreference)=>void|Promise<void>;onDiscover:()=>Promise<ModelInfo[]>}){
 const [address,setAddress]=useState(value.address),[port,setPort]=useState(String(value.port)),[model,setModel]=useState(value.model),[message,setMessage]=useState(''),[models,setModels]=useState<ModelInfo[]>([]),[busy,setBusy]=useState(false),dirty=useRef(false),sequence=useRef(0);
 useEffect(()=>{if(!dirty.current){setAddress(value.address);setPort(String(value.port));setModel(value.model);}},[value.address,value.port,value.model]);
 useEffect(()=>()=>{sequence.current++;},[]);
 const changed=()=>{dirty.current=true;sequence.current++;setBusy(false);setModels([]);setMessage('');};
 const save=async()=>{try{const p=Number(port);modelEndpoint(address.trim(),p);await onConfigure({address:address.trim(),port:p,model:model.trim()});dirty.current=false;setMessage('Настройки сохранены. Соединение ещё не проверялось.');}catch(error){setMessage(String(error));}};
 const discover=async()=>{const request=++sequence.current;setBusy(true);setMessage('Проверка соединения…');setModels([]);try{const result=await onDiscover();if(request!==sequence.current)return;setModels(result);setMessage(result.length?`Сервер доступен. Найдено моделей: ${result.length}.`:'Сервер доступен, но список моделей пуст.');}catch(error){if(request===sequence.current)setMessage(`Соединение не установлено: ${String(error)}`);}finally{if(request===sequence.current)setBusy(false);}};
 const unsaved=address.trim()!==value.address||Number(port)!==value.port;
 return <div className="assistant-connection"><label>Адрес сервера<input aria-label="Адрес сервера модели" value={address} onChange={e=>{changed();setAddress(e.target.value);}} /></label><label>Порт<input aria-label="Порт сервера модели" type="number" min="1" max="65535" value={port} onChange={e=>{changed();setPort(e.target.value);}}/></label><label>Модель<input aria-label="Модель ассистента" maxLength={512} value={model} onChange={e=>{dirty.current=true;setModel(e.target.value);}}/></label><button onClick={()=>void save()}>Сохранить подключение</button><button disabled={busy||unsaved} onClick={()=>void discover()}>Проверить соединение</button>{models.length>0&&<label>Найденные модели<select aria-label="Найденные модели" value={models.some(item=>item.id===model)?model:''} onChange={e=>{dirty.current=true;setModel(e.target.value);}}><option value="">Выберите модель</option>{models.map(item=><option key={item.id} value={item.id}>{item.id}</option>)}</select></label>}<p>Адрес и модель сохраняются в настройках приложения, а не в проекте. Проверка запрашивает у сервера только список моделей; чат и действия ассистента ещё не подключены.</p>{message&&<p role="status">{message}</p>}</div>;
}
