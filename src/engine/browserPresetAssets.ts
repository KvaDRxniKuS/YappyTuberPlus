import type {RigPreset} from '../types';
import {assetIdsOfPreset,assetOwnersOfPreset,readAssetBlob,restoreAssetBlob,unresolvedAssetIds} from './assets';
export interface BrowserAssetFile {id:string;file:File;name:string;mime:string}
/** Use only explicitly selected files and sidecar manifests. Never fetch paths. */
export async function browserAssetFiles(required:Set<string>,files:readonly File[]):Promise<BrowserAssetFile[]>{
 const pathOf=(file:File)=>(file.webkitRelativePath||file.name).replace(/\\/g,'/');
 const paths=new Map(files.map(file=>[pathOf(file),file]));const found=new Map<string,BrowserAssetFile>();
 for(const manifest of files.filter(file=>file.name==='index.json')){
  let raw:unknown;try{raw=JSON.parse(await manifest.text());}catch{continue;}
  if(!raw||typeof raw!=='object'||!Array.isArray((raw as {assets?:unknown}).assets))continue;
  const path=pathOf(manifest),base=path.slice(0,path.lastIndexOf('/')+1);
  for(const entry of (raw as {assets:unknown[]}).assets){
   if(!entry||typeof entry!=='object')continue;const e=entry as Record<string,unknown>;
   if(typeof e.id!=='string'||!required.has(e.id)||typeof e.file!=='string'||!e.file||/[\\/]/.test(e.file)||e.file==='.'||e.file==='..')continue;
   const file=paths.get(base+e.file);if(!file)continue;
   if(typeof e.size==='number'&&e.size!==file.size)continue;
   const mime=typeof e.mime==='string'&&/^[\w.+-]+\/[\w.+-]+$/.test(e.mime)?e.mime:file.type||'application/octet-stream';
   found.set(e.id,{id:e.id,file,name:typeof e.name==='string'?e.name:file.name,mime});
  }
 }
 return [...found.values()];
}
export async function missingBrowserAssetIds(preset:RigPreset):Promise<string[]>{
 const unresolved=unresolvedAssetIds(assetIdsOfPreset(preset)),missing:string[]=[];
 for(const id of unresolved)if(!await readAssetBlob(id))missing.push(id);
 return missing;
}
export function browserMissingOwners(preset:RigPreset,ids:readonly string[]):string[]{
 const owners=assetOwnersOfPreset(preset);return [...new Set(ids.flatMap(id=>owners.get(id)??[id]))];
}
export async function restoreBrowserPresetAssets(preset:RigPreset,files:readonly File[]):Promise<number>{
 const entries=await browserAssetFiles(assetIdsOfPreset(preset),files);
 for(const e of entries)await restoreAssetBlob(e.id,new Blob([e.file],{type:e.mime}),{name:e.name,mime:e.mime});
 return entries.length;
}
