import {defaultWorkspace,dockId,readWorkspace,type Workspace} from './workspace';
export interface WorkspaceProfile {id:string;name:string;workspace:Workspace}
export interface WorkspaceProfiles {selected:string;items:WorkspaceProfile[]}
export const reservedProfileName=(name:string)=>['изменённая раскладка','измененная раскладка','стандартная'].includes(name.trim().toLocaleLowerCase());
export const STANDARD_PROFILE='standard',MODIFIED_PROFILE='modified';
export function readWorkspaceProfiles(raw:unknown):WorkspaceProfiles{
 if(!raw||typeof raw!=='object')return {selected:STANDARD_PROFILE,items:[]};
 const source=raw as WorkspaceProfiles,seen=new Set<string>();const items=(Array.isArray(source.items)?source.items:[]).filter(p=>p&&typeof p.id==='string'&&![STANDARD_PROFILE,MODIFIED_PROFILE].includes(p.id)&&!seen.has(p.id)&&!!seen.add(p.id)&&typeof p.name==='string'&&!!p.name.trim()&&!reservedProfileName(p.name)).map(p=>({id:p.id,name:p.name,workspace:readWorkspace(p.workspace)}));
 return {selected:items.some(p=>p.id===source.selected)||source.selected===MODIFIED_PROFILE?source.selected:STANDARD_PROFILE,items};
}
export function createWorkspaceProfile(book:WorkspaceProfiles,workspace:Workspace):WorkspaceProfiles{
 let name='Новая раскладка',n=0;while(book.items.some(p=>p.name===name))name=`Новая раскладка ${++n}`;
 const id=dockId();return {selected:id,items:[...book.items,{id,name,workspace:structuredClone(workspace)}]};
}
export function renameWorkspaceProfile(book:WorkspaceProfiles,id:string,name:string):WorkspaceProfiles{
 name=name.trim();if(!name||reservedProfileName(name)||book.items.some(p=>p.id!==id&&p.name===name)||!book.items.some(p=>p.id===id))return book;
 return {...book,items:book.items.map(p=>p.id===id?{...p,name}:p)};
}
export function deleteWorkspaceProfile(book:WorkspaceProfiles,id:string):WorkspaceProfiles{
 if(!book.items.some(p=>p.id===id))return book;return {selected:book.selected===id?MODIFIED_PROFILE:book.selected,items:book.items.filter(p=>p.id!==id)};
}
export function trackWorkspaceProfile(book:WorkspaceProfiles,workspace:Workspace):WorkspaceProfiles{
 if(book.selected===MODIFIED_PROFILE&&JSON.stringify(workspace)===JSON.stringify(defaultWorkspace()))return {...book,selected:STANDARD_PROFILE};
 if(book.selected===STANDARD_PROFILE)return JSON.stringify(workspace)===JSON.stringify(defaultWorkspace())?book:{...book,selected:MODIFIED_PROFILE};
 const profile=book.items.find(p=>p.id===book.selected);if(!profile||JSON.stringify(profile.workspace)===JSON.stringify(workspace))return book;
 return {...book,items:book.items.map(p=>p.id===profile.id?{...p,workspace:structuredClone(workspace)}:p)};
}
