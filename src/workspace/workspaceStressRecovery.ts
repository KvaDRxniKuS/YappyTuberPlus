import {readWorkspace,type Workspace} from '../engine/workspace';
const BACKUP='yappy.workspace-test.backup.v1',WORKSPACE='yappytuberplus.workspace.v1';
/** Save only view membership, never project text. Refuse to start a destructive
 * layout experiment if its restart recovery cannot be written. */
export function rememberWorkspaceTest(workspace:Workspace,storage:Storage=localStorage){storage.setItem(BACKUP,JSON.stringify({schema:1,workspace}));}
export function readWorkspaceBeforeTest(storage:Storage=localStorage):Workspace|null{try{const value=JSON.parse(storage.getItem(BACKUP)??'null');return value?.schema===1&&value.workspace?.version===1&&Array.isArray(value.workspace.panels)?readWorkspace(value.workspace):null;}catch{return null;}}
/** Write the restored layout before clearing recovery. This also makes repeated
 * StrictMode initializers/restarts safe; reading a backup never consumes it. */
export function completeWorkspaceTest(workspace:Workspace,storage:Storage=localStorage){storage.setItem(WORKSPACE,JSON.stringify(workspace));storage.removeItem(BACKUP);}
