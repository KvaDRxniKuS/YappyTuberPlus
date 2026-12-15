import {useEffect,useState,type Dispatch,type SetStateAction} from 'react';
import {X} from 'lucide-react';
import {AUTOSAVE_MINUTES,type EditorPreferences} from '../engine/editorPreferences';
export function EditorSettingsDialog({value,onChange,onClose}:{value:EditorPreferences;onChange:Dispatch<SetStateAction<EditorPreferences>>;onClose:()=>void}){
 useEffect(()=>{const key=(event:KeyboardEvent)=>{if(event.key==='Escape'&&!event.defaultPrevented){event.preventDefault();event.stopPropagation();onClose();}};window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);},[onClose]);
 const [tab,setTab]=useState<'save'|'motion'>('save');const patch=(next:Partial<EditorPreferences>)=>onChange(old=>({...old,...next}));
 return <div className="dialog-backdrop" onKeyDown={e=>{if(e.key==='Escape')onClose();}} onMouseDown={e=>{if(e.target===e.currentTarget)onClose();}}><section className="module-dialog editor-settings-dialog" role="dialog" aria-modal="true" aria-label="Параметры приложения">
  <header className="workspace-view-heading"><h2>Параметры</h2><button className="icon-button" aria-label="Закрыть параметры" onClick={onClose}><X size={18}/></button></header>
  <nav role="tablist" aria-label="Настройки приложения"><button role="tab" aria-selected={tab==='save'} onClick={()=>setTab('save')}>Автосохранение</button><button role="tab" aria-selected={tab==='motion'} onClick={()=>setTab('motion')}>Анимации</button></nav>
  {tab==='save'?<div className="editor-settings-fields">
   <label><input type="checkbox" checked={value.autosave} onChange={e=>patch({autosave:e.target.checked})}/>Автоматически сохранять файл</label>
   <label>Интервал, минут<select aria-label="Интервал автосохранения" disabled={!value.autosave} value={value.autosaveMinutes} onChange={e=>patch({autosaveMinutes:Number(e.target.value)})}>{AUTOSAVE_MINUTES.map(n=><option key={n} value={n}>{n}</option>)}</select></label>
   <p>Запись в файл начинается после первого сохранения с выбором пути. Для экспериментов отключите автосохранение или создайте копию проекта.</p>
   <label><input type="checkbox" checked={value.warnUnsaved} onChange={e=>patch({warnUnsaved:e.target.checked})}/>Предупреждать о несохранённых изменениях при выходе</label>
   <p>Восстановление сессии сохраняет рабочее состояние редактора отдельно и не означает, что исходный файл обновлён.</p>
  </div>:<div className="editor-settings-fields">
   <label><input type="checkbox" checked={value.animations} onChange={e=>patch({animations:e.target.checked})}/>Анимации редактора</label>
   <label>Длительность перехода, мс<input type="range" aria-label="Длительность анимаций" min="50" max="500" step="10" disabled={!value.animations} value={value.animationMs} onChange={e=>patch({animationMs:Number(e.target.value)})}/><output>{value.animationMs}</output></label>
   <p>Изменение применяется сразу; анимация только отображает переход и не задерживает сохранение или перенос.</p>
  </div>}
 </section></div>;
}
