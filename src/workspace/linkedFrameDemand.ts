import {dockLeaves,panelHost,windowDockRoot,type Workspace} from '../engine/workspace';
/** Objects is a static tree and never consumes live frames. Unknown/missing
 * metadata is conservative: keep frames until the layout becomes clear. */
export function linkedHostNeedsFrames(workspace:Workspace,host:string):boolean{
 const root=windowDockRoot(workspace,host),leaves=dockLeaves(root);if(!leaves.length)return true;
 const panels=workspace.panels.filter(panel=>panel.window==='open'&&panelHost(panel)===host);
 return leaves.some(leaf=>{const panel=panels.find(item=>item.id===leaf.active);return !panel||panel.kind!=='objects';});
}
