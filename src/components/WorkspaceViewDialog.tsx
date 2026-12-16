import {useEffect,useRef,useState,type Dispatch,type SetStateAction} from 'react';
import {Menu,Copy,Plus,Trash2,X} from 'lucide-react';
import {defaultWorkspace,PANEL_TITLES,readWorkspace,type PanelKind,type Workspace} from '../engine/workspace';
import {createWorkspaceProfile,deleteWorkspaceProfile,renameWorkspaceProfile,type WorkspaceProfiles} from '../engine/workspaceProfiles';
import {hideWorkspacePanels,panelIsOpen,restoreWorkspacePanels} from '../engine/workspaceVisibility';
interface Batch {workspace:Workspace;ids:string[]}
const independent=new Set<PanelKind>(['objects','scene','globals','inputs','modules','assistant']);
export function WorkspaceViewDialog({value,onChange,onCreate,onOpen,onClose,selectedObject,book,setBook}:{value:Workspace;onChange:(w:Workspace)=>Promise<void>;onCreate:(kind:PanelKind,binding:string)=>void;onOpen:(kind:PanelKind,binding:string)=>void;onClose:()=>void;selectedObject:string;book:WorkspaceProfiles;setBook:Dispatch<SetStateAction<WorkspaceProfiles>>}){
 const [busy,setBusy]=useState(false),[error,setError]=useState(''),[draft,setDraft]=useState('');
 const batches=useRef<Record<string,Batch>>({});
 useEffect(()=>{try{const raw=JSON.parse(localStorage.getItem('yappy.hidden-panel-batches.v1')??'{}');for(const [key,batch] of Object.entries(raw)){const b=batch as Batch;if(b&&Array.isArray(b.ids))batches.current[key]={workspace:readWorkspace(b.workspace),ids:b.ids.filter(id=>typeof id==='string')};}}catch{}},[]);
 const profile=book.items.find(p=>p.id===book.selected);
 useEffect(()=>setDraft(profile?.name??(book.selected==='standard'?'Стандартная':'Изменённая раскладка')),[book.selected,profile?.name]);
 useEffect(()=>{const key=(e:KeyboardEvent)=>{if(e.key==='Escape'&&!busy)onClose();};window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);},[busy,onClose]);
 const apply=async(next:Workspace)=>{setBusy(true);setError('');try{await onChange(next);}catch(e){setError(String(e));throw e;}finally{setBusy(false);}};
 const remember=(key:string,ids:string[])=>{batches.current[key]={workspace:structuredClone(value),ids};try{localStorage.setItem('yappy.hidden-panel-batches.v1',JSON.stringify(batches.current));}catch{}};
 const toggle=(kind:PanelKind,family?:'auto'|'fixed')=>{
  const candidates=value.panels.filter(p=>p.kind===kind&&(!family||(p.binding==='auto')===(family==='auto'))),visible=candidates.filter(p=>panelIsOpen(value,p)),key=`${kind}:${family??'all'}`;
  if(visible.length){remember(key,visible.map(p=>p.id));void apply(hideWorkspacePanels(value,new Set(visible.map(p=>p.id)))).catch(()=>{});return;}
  const batch=batches.current[key],ids=batch?.ids.filter(id=>candidates.some(p=>p.id===id))??[];
  if(ids.length){void apply(restoreWorkspacePanels(value,batch.workspace,new Set(ids))).catch(()=>{});return;}
  if(family&&candidates.length){void apply(restoreWorkspacePanels(value,value,new Set(candidates.map(p=>p.id)))).catch(()=>{});return;}
  onOpen(kind,family==='fixed'?selectedObject:'auto');
 };
 const choose=async(id:string)=>{if(id==='modified')return;const next=id==='standard'?defaultWorkspace():book.items.find(p=>p.id===id)?.workspace;if(!next)return;const previous=book;setBook({...book,selected:id});try{await apply(readWorkspace(next));}catch{setBook(previous);}};
 return <div className="dialog-backdrop" onMouseDown={e=>{if(e.target===e.currentTarget&&!busy)onClose();}}><section className="module-dialog workspace-view-dialog" role="dialog" aria-modal="true" aria-label="Вид">
  <header className="workspace-view-heading"><div><small>РАБОЧАЯ ОБЛАСТЬ</small><h2>Вид</h2></div><button disabled={busy} className="icon-button" aria-label="Закрыть вид" onClick={onClose}><X size={18}/></button></header>
  <div className="workspace-profile-field"><input aria-label="Имя раскладки" disabled={!profile||busy} value={draft} onChange={e=>setDraft(e.target.value)} onBlur={()=>{setBook(previous=>renameWorkspaceProfile(previous,book.selected,draft));setDraft(profile?.name??draft);}} onKeyDown={e=>{if(e.key==='Enter')e.currentTarget.blur();if(e.key==='Escape')setDraft(profile?.name??'');}}/>
   <span className="workspace-profile-select"><Menu size={16} aria-hidden="true"/><select aria-label="Раскладка" disabled={busy} value={book.selected} onChange={e=>void choose(e.target.value)}><option value="standard">Стандартная</option>{book.selected==='modified'&&<option value="modified" hidden disabled>Изменённая раскладка</option>}{book.items.map(p=><option key={p.id} value={p.id}>{p.name}</option>)}</select></span>
   <button className="icon-button" disabled={busy} aria-label="Создать раскладку" title="Создать копию текущей раскладки" onClick={()=>setBook(previous=>createWorkspaceProfile(previous,value))}><Plus size={17}/></button><button className="icon-button danger" disabled={!profile||busy} aria-label="Удалить раскладку" onClick={()=>setBook(previous=>deleteWorkspaceProfile(previous,book.selected))}><Trash2 size={16}/></button>
  </div>
  <p className="workspace-view-note">Панели учитываются во всех окнах. Пользовательская раскладка обновляется автоматически.</p>
  <div className="workspace-panel-list">{(Object.keys(PANEL_TITLES) as PanelKind[]).map(kind=>{const panels=value.panels.filter(p=>p.kind===kind&&panelIsOpen(value,p)),split=!independent.has(kind);return <div className="workspace-panel-row" data-panel-kind={kind} key={kind}>
   <button className={panels.length?'active':''} aria-label={`Панели: ${PANEL_TITLES[kind]}`} aria-pressed={!!panels.length} disabled={busy} onClick={()=>toggle(kind)}>{PANEL_TITLES[kind]}</button>
   {(split?['auto','fixed'] as const:['auto'] as const).map(family=><div className="workspace-family" key={family}>{split&&<button disabled={busy} className={panels.some(p=>(p.binding==='auto')===(family==='auto'))?'active':''} aria-pressed={panels.some(p=>(p.binding==='auto')===(family==='auto'))} aria-label={`${PANEL_TITLES[kind]}: ${family==='auto'?'авто':'фикс'}`} onClick={()=>toggle(kind,family)}>{family==='auto'?'Авто':'Фикс'}</button>}<button disabled={busy} className="icon-button" aria-label={`Копия ${family==='fixed'?'фикс':'авто'}: ${PANEL_TITLES[kind]}`} onClick={()=>onCreate(kind,family==='fixed'?selectedObject:'auto')}><Copy size={13}/></button></div>)}
  </div>;})}</div>{error&&<p role="alert">{error}</p>}
 </section></div>;
}
