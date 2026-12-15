import {TabStrip} from './TabStrip';
import {SHORTCUT_GROUPS} from '../engine/shortcuts';
import {useEffect,useState,type Dispatch,type SetStateAction} from 'react';
import {X} from 'lucide-react';
import {AUTOSAVE_MINUTES,MOTION_TYPES,type MotionType,type EditorPreferences} from '../engine/editorPreferences';
export function EditorSettingsDialog({value,onChange,onClose}:{value:EditorPreferences;onChange:Dispatch<SetStateAction<EditorPreferences>>;onClose:()=>void}){
 useEffect(()=>{const key=(event:KeyboardEvent)=>{if(event.key==='Escape'&&!event.defaultPrevented){event.preventDefault();event.stopPropagation();onClose();}};window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);},[onClose]);
 const [tab,setTab]=useState<'save'|'motion'|'keys'>('save');const patch=(next:Partial<EditorPreferences>)=>onChange(old=>({...old,...next}));
 return <div className="dialog-backdrop" onKeyDown={e=>{if(e.key==='Escape')onClose();}} onMouseDown={e=>{if(e.target===e.currentTarget)onClose();}}><section className="module-dialog editor-settings-dialog" role="dialog" aria-modal="true" aria-label="Параметры приложения">
  <header className="workspace-view-heading"><h2>Параметры</h2><button className="icon-button" aria-label="Закрыть параметры" onClick={onClose}><X size={18}/></button></header>
  <div className="editor-settings-layout"><TabStrip label="Настройки приложения" orientation="vertical" value={tab} onChange={id=>setTab(id as typeof tab)} items={[{id:'save',label:'Автосохранение'},{id:'motion',label:'Анимации'},{id:'keys',label:'Горячие клавиши'}]}/><div className="editor-settings-content" role="tabpanel">

  {tab==='save'?<div className="editor-settings-fields">
   <label><input type="checkbox" checked={value.autosave} onChange={e=>patch({autosave:e.target.checked})}/>Автоматически сохранять файл</label>
   <label>Интервал, минут<select aria-label="Интервал автосохранения" disabled={!value.autosave} value={value.autosaveMinutes} onChange={e=>patch({autosaveMinutes:Number(e.target.value)})}>{AUTOSAVE_MINUTES.map(n=><option key={n} value={n}>{n}</option>)}</select></label>
   <p>Запись в файл начинается после первого сохранения с выбором пути. Для экспериментов отключите автосохранение или создайте копию проекта.</p>
   <label><input type="checkbox" checked={value.warnUnsaved} onChange={e=>patch({warnUnsaved:e.target.checked})}/>Предупреждать о несохранённых изменениях при выходе</label>
   <p>Восстановление сессии сохраняет рабочее состояние редактора отдельно и не означает, что исходный файл обновлён.</p>
  </div>:tab==='keys'?<div className="editor-settings-fields">{SHORTCUT_GROUPS.map(group=><section key={group.title}><h3>{group.title}</h3>{group.items.map(([keys,label])=><div className="shortcut-guide-row" key={keys}><kbd>{keys}</kbd><span>{label}</span></div>)}</section>)}</div>:<div className="editor-settings-fields">
   <label><input type="checkbox" checked={value.animations} onChange={e=>patch({animations:e.target.checked})}/>Анимации редактора</label>
   {(Object.keys(MOTION_TYPES) as MotionType[]).map(key=><div key={key} className="editor-motion-row"><label><input type="checkbox" disabled={!value.animations} checked={value.motion[key].enabled} onChange={e=>patch({motion:{...value.motion,[key]:{...value.motion[key],enabled:e.target.checked}}})}/>{MOTION_TYPES[key]}</label><label>мс<input type="number" min="0" max="2000" step="10" aria-label={`Длительность: ${MOTION_TYPES[key]}`} value={value.motion[key].ms} disabled={!value.animations||!value.motion[key].enabled} onChange={e=>patch({motion:{...value.motion,[key]:{...value.motion[key],ms:Math.max(0,Math.min(2000,Number(e.target.value)))}}})}/></label></div>)}
   <p>Изменение применяется сразу; анимация только отображает переход и не задерживает сохранение или перенос.</p>
  </div>}
 </div></div></section></div>;
}
