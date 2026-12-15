import {APP_COMMANDS,readCommandBindings,writeCommandBinding,resetCommandBindings} from '../engine/commandBindings';
import {useTabContentMotion} from '../workspace/useTabContentMotion';
import {TabStrip} from './TabStrip';
import {readToolBindings,writeToolBinding,resetToolBindings} from '../engine/toolBindings';
import {SHORTCUT_GROUPS,TOOL_SHORTCUTS} from '../engine/shortcuts';
import {useEffect,useRef,useState,type Dispatch,type SetStateAction} from 'react';
import {X} from 'lucide-react';
import {AUTOSAVE_MINUTES,MOTION_TYPES,type MotionType,type EditorPreferences} from '../engine/editorPreferences';
export function EditorSettingsDialog({value,onChange,onClose,initialTab='save'}:{initialTab?:'save'|'motion'|'keys';value:EditorPreferences;onChange:Dispatch<SetStateAction<EditorPreferences>>;onClose:()=>void}){
 const [commands,setCommands]=useState(readCommandBindings);
 const [bindings,setBindings]=useState(readToolBindings),[bindingError,setBindingError]=useState('');
 useEffect(()=>{const sync=()=>setBindings(readToolBindings());window.addEventListener('storage',sync);return()=>window.removeEventListener('storage',sync);},[]);
 useEffect(()=>{const key=(event:KeyboardEvent)=>{if(event.key==='Escape'&&!event.defaultPrevented){event.preventDefault();event.stopPropagation();onClose();}};window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);},[onClose]);
 const [tab,setTab]=useState<'save'|'motion'|'keys'>(initialTab);const contentRef=useRef<HTMLDivElement>(null);useTabContentMotion(contentRef,tab,['save','motion','keys'].indexOf(tab),'vertical');const patch=(next:Partial<EditorPreferences>)=>onChange(old=>({...old,...next}));
 return <div className="dialog-backdrop" onKeyDown={e=>{if(e.key==='Escape')onClose();}} onMouseDown={e=>{if(e.target===e.currentTarget)onClose();}}><section className="module-dialog editor-settings-dialog" role="dialog" aria-modal="true" aria-label="Параметры приложения">
  <header className="workspace-view-heading"><h2>Параметры</h2><button className="icon-button" aria-label="Закрыть параметры" onClick={onClose}><X size={18}/></button></header>
  <div className="editor-settings-layout"><TabStrip label="Настройки приложения" orientation="vertical" value={tab} onChange={id=>setTab(id as typeof tab)} items={[{id:'save',label:'Автосохранение'},{id:'motion',label:'Анимации'},{id:'keys',label:'Горячие клавиши'}]}/><div ref={contentRef} className="editor-settings-content" role="tabpanel">

  {tab==='save'?<div className="editor-settings-fields">
   <label><input type="checkbox" checked={value.autosave} onChange={e=>patch({autosave:e.target.checked})}/>Автоматически сохранять файл</label>
   <label>Интервал, минут<select aria-label="Интервал автосохранения" disabled={!value.autosave} value={value.autosaveMinutes} onChange={e=>patch({autosaveMinutes:Number(e.target.value)})}>{AUTOSAVE_MINUTES.map(n=><option key={n} value={n}>{n}</option>)}</select></label>
   <p>Запись в файл начинается после первого сохранения с выбором пути. Для экспериментов отключите автосохранение или создайте копию проекта.</p>
   <label><input type="checkbox" checked={value.warnUnsaved} onChange={e=>patch({warnUnsaved:e.target.checked})}/>Предупреждать о несохранённых изменениях при выходе</label>
   <p>Восстановление сессии сохраняет рабочее состояние редактора отдельно и не означает, что исходный файл обновлён.</p>
  </div>:tab==='keys'?<div className="editor-settings-fields"><h3>Команды приложения</h3>{APP_COMMANDS.map(item=><label key={item.id}>{item.label}<input readOnly aria-label={`Команда: ${item.label}`} value={commands[item.id]??item.key} onKeyDown={event=>{if(event.key==='Escape'||event.key==='Tab')return;event.preventDefault();event.stopPropagation();try{setCommands(writeCommandBinding(item.id,event.nativeEvent));setBindingError('');}catch(error){setBindingError(String(error));}}}/></label>)}<button onClick={()=>{resetCommandBindings();setCommands({});setBindingError('');}}>Сбросить команды</button><h3>Инструменты сцены · переназначение</h3>{TOOL_SHORTCUTS.map(item=><label key={item.tool}>{item.label}<input aria-label={`Клавиша: ${item.label}`} readOnly value={(bindings[item.tool]??item.code).replace('Key','')} onKeyDown={event=>{if(event.key==='Escape'||event.key==='Tab')return;event.preventDefault();event.stopPropagation();try{if(event.ctrlKey||event.metaKey||event.altKey||event.shiftKey)throw new Error('Для инструмента выберите букву без модификаторов.');setBindings(writeToolBinding(item.tool,event.code,TOOL_SHORTCUTS));setBindingError('');}catch(error){setBindingError(String(error));}}}/></label>)}{bindingError&&<p role="alert">{bindingError}</p>}<button onClick={()=>{resetToolBindings();setBindings({});setBindingError('');}}>Сбросить клавиши инструментов</button><p>Контекстные команды текстового редактора и дерева сохраняют штатные сочетания. Ниже — памятка по контекстам.</p>{SHORTCUT_GROUPS.map(group=><section key={group.title}><h3>{group.title}</h3>{group.items.map(([keys,label])=><div className="shortcut-guide-row" key={keys}><kbd>{keys}</kbd><span>{label}</span></div>)}</section>)}</div>:<div className="editor-settings-fields">
   <label><input type="checkbox" checked={value.animations} onChange={e=>patch({animations:e.target.checked})}/>Анимации редактора</label>
   {(Object.keys(MOTION_TYPES) as MotionType[]).map(key=><div key={key} className="editor-motion-row"><label><input type="checkbox" disabled={!value.animations} checked={value.motion[key].enabled} onChange={e=>patch({motion:{...value.motion,[key]:{...value.motion[key],enabled:e.target.checked}}})}/>{MOTION_TYPES[key]}</label><label>мс<input type="number" min="0" max="2000" step="10" aria-label={`Длительность: ${MOTION_TYPES[key]}`} value={value.motion[key].ms} disabled={!value.animations||!value.motion[key].enabled} onChange={e=>patch({motion:{...value.motion,[key]:{...value.motion[key],ms:Math.max(0,Math.min(2000,Number(e.target.value)))}}})}/></label></div>)}
   <p>Изменение применяется сразу; анимация только отображает переход и не задерживает сохранение или перенос.</p>
  </div>}
 </div></div></section></div>;
}
