import {dockLeaves,filterDock,placeDockTab,type PanelInstance,type Workspace} from './workspace';
export const panelIsOpen=(w:Workspace,p:PanelInstance)=>p.window==='open'||!p.window&&dockLeaves(w.root).some(l=>l.tabs.includes(p.id));
export function hideWorkspacePanels(w:Workspace,ids:Set<string>):Workspace{
 return {...w,root:filterDock(w.root,id=>!ids.has(id)),panels:w.panels.map(p=>ids.has(p.id)&&p.window?{...p,window:'hidden'}:p)};
}
export function restoreWorkspacePanels(w:Workspace,saved:Workspace,ids:Set<string>):Workspace{
 const restoring=saved.panels.filter(p=>ids.has(p.id)&&w.panels.some(now=>now.id===p.id&&!panelIsOpen(w,now)));
 if(!restoring.length)return w;
 const restoredIds=new Set(restoring.map(p=>p.id));let root=w.root;const detached={...w.detached};
 const main=restoring.filter(p=>!p.window),mainIds=new Set(main.map(p=>p.id));
 const without=filterDock(saved.root,id=>!mainIds.has(id));
 if(main.length&&JSON.stringify(without)===JSON.stringify(root))root=saved.root;
 else for(const p of main){const oldLeaf=dockLeaves(saved.root).find(l=>l.tabs.includes(p.id));const target=dockLeaves(root).find(l=>oldLeaf?.tabs.some(id=>l.tabs.includes(id)));const next=oldLeaf?.tabs.slice(oldLeaf.tabs.indexOf(p.id)+1).find(id=>target?.tabs.includes(id));root=placeDockTab(root,p.id,target?.id??dockLeaves(root).at(-1)?.id??null,'center',next);}
 for(const p of restoring.filter(p=>p.window)){
  const host=p.host??p.id,tree=detached[host]??null;
  if(!dockLeaves(tree).some(l=>l.tabs.includes(p.id)))detached[host]=placeDockTab(tree,p.id,null,'center');
 }
 return {...w,root,detached,panels:w.panels.map(p=>{if(!restoredIds.has(p.id))return p;const original=restoring.find(old=>old.id===p.id)!;const {host:_,window:__,...local}=p;return original.window?{...local,host:original.host??original.id,window:'open'}:local;})};
}
