import type {ReactNode} from "react";
import {X,Layers3} from "lucide-react";
/** One secondary toolbar: generation is always visible, no empty tool tabs. */
export function ArtMeshToolsPanel({name,onClose,tools,mesh}:{name:string;onClose:()=>void;tools:ReactNode;mesh:ReactNode}){
 return <aside className="artmesh-panel artmesh-toolbar" aria-label="Редактор артмеша">
  <div className="artmesh-toolbar-title" title={name}><Layers3 size={14}/><span>{name}</span></div>
  <div className="artmesh-panel-body">
   <div className="artmesh-action-group" role="group" aria-label="Генерация и перенос сетки">{mesh}</div>
   <div className="artmesh-action-group artmesh-vertex-actions" role="group" aria-label="Действия с вершинами">{tools}</div>
  </div>
  <button className="artmesh-toolbar-close" aria-label="Закрыть панель артмеша" title="Скрыть бар артмеша" onClick={onClose}><X size={15}/></button>
 </aside>;
}
