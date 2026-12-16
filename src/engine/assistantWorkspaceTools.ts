import {dockLeaves,findDock,moveWorkspacePanel,panelHost,rootOf,type DockEdge,type Workspace} from './workspace';

/** A snapshot token is compared before any mutation. It is not an auth token. */
export function assistantWorkspaceRevision(workspace:Workspace):string{return JSON.stringify(workspace);}
export function inspectAssistantWorkspace(workspace:Workspace){
 return {revision:assistantWorkspaceRevision(workspace),panels:workspace.panels.map(panel=>({id:panel.id,kind:panel.kind,binding:panel.binding,host:panel.window?panelHost(panel):null,window:panel.window??null})),groups:dockLeaves(workspace.root).map(group=>({id:group.id,tabs:[...group.tabs],active:group.active}))};
}
export interface AssistantWorkspaceMove {panelId:string;targetId:string|null;edge:DockEdge;before?:string;expectedRevision:string}
/** Prepares only same-window layout changes. Calling code must flush editor
 * drafts and commit through the workspace owner; this never opens/moves windows. */
export function prepareAssistantWorkspaceMove(workspace:Workspace,command:AssistantWorkspaceMove):Workspace{
 if(command.expectedRevision!==assistantWorkspaceRevision(workspace))throw new Error('Раскладка изменилась; нужно получить актуальное состояние.');
 if(!['center','left','right','top','bottom'].includes(command.edge)||typeof command.panelId!=='string'||(command.targetId!==null&&typeof command.targetId!=='string'))throw new Error('Неверные аргументы встраивания.');
 const panel=workspace.panels.find(item=>item.id===command.panelId);if(!panel||panel.window)throw new Error('Панель не находится в основном окне.');
 const root=rootOf(workspace,null),source=dockLeaves(root).find(group=>group.tabs.includes(command.panelId));if(!source)throw new Error('Панель не открыта.');
 const target=command.targetId?findDock(root,command.targetId):root;if(!target)throw new Error('Цель не найдена.');
 if(command.before!==undefined){if(command.edge!=='center'||typeof command.before!=='string'||!(target.type==='tabs'?target:dockLeaves(target)[0])?.tabs.includes(command.before))throw new Error('Некорректная позиция вкладки.');}
 return moveWorkspacePanel(workspace,command.panelId,null,command.targetId,command.edge,command.before);
}
