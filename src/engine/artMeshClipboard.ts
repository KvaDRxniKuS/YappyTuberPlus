import type {RigObject} from "../types";
import type {ArtDeformation,ArtOffsets} from "./artDeformation";
import {readArtMesh,readArtOffsets} from "./artMeshRuntime";
import {readStates,writeStates} from "./states";
import {replaceArtStateMesh} from "./artMeshStates";
export interface ArtMeshClip {mesh:ArtDeformation;pose:ArtOffsets;width:number;height:number}
export type ArtMeshPasteScale="local"|"fit";
let held:ArtMeshClip|null=null;
const CLIP_KEY='yappytuberplus.artmesh.clip.v1';
function save(clip:ArtMeshClip){held=copy(clip);try{localStorage.setItem(CLIP_KEY,JSON.stringify(held));}catch{}}
function copy(clip:ArtMeshClip):ArtMeshClip {
 if(!Number.isFinite(clip.width)||!Number.isFinite(clip.height)||clip.width<=0||clip.height<=0)throw new Error("Invalid clipboard dimensions");
 const mesh=readArtMesh(clip.mesh);return {...clip,mesh,pose:readArtOffsets(clip.pose,mesh)};
}
/** Shared across workspace windows; validated copies never share mutable project arrays. */
export function holdArtMesh(object:RigObject):void {
 if(!object.artMesh)throw new Error("Нет артмеша для копирования.");
 save({mesh:object.artMesh,pose:object.artPose??{},width:object.width,height:object.height});
}
export function heldArtMesh():ArtMeshClip|null{try{const raw=localStorage.getItem(CLIP_KEY);if(raw)held=copy(JSON.parse(raw));}catch{}return held?structuredClone(copy(held)):null;}
/** Full replacement transaction. No numeric-grid resampling or ID guessing.
 * UV stay normalized; fit scales rest and, optionally, authored local offsets. */
export function pasteArtMesh(object:RigObject,source:ArtMeshClip,scale:ArtMeshPasteScale,includePose:boolean):RigObject {
 const clip=copy(source);
 if(!["sprite","shape","media","group"].includes(object.kind??"sprite")||!Number.isFinite(object.width)||!Number.isFinite(object.height)||object.width<=0||object.height<=0)throw new Error("Для вставки нужны положительные размеры объекта.");
 if(scale!=="local"&&scale!=="fit")throw new Error("Invalid art paste scale");
 let nextId=object.artMesh?.nextId??0;
 if(!Number.isSafeInteger(nextId+clip.mesh.vertices.length))throw new Error("Unsafe clipboard vertex IDs");
 const ids=new Map(clip.mesh.vertices.map(v=>[v.id,`v${nextId++}`]));
 const sx=scale==="fit"?object.width/clip.width:1,sy=scale==="fit"?object.height/clip.height:1;
 const artMesh:ArtDeformation={schema:1,nextId,vertices:clip.mesh.vertices.map(v=>({id:ids.get(v.id)!,rest:{x:v.rest.x*sx,y:v.rest.y*sy},uv:{...v.uv}})),triangles:clip.mesh.triangles.map(t=>t.map(id=>ids.get(id)!) as [string,string,string])};
 if(clip.mesh.manualEdges)artMesh.manualEdges=clip.mesh.manualEdges.map(edge=>edge.map(id=>ids.get(id)!) as [string,string]);
 for(const field of ["manualFaces","excludedFaces"] as const)if(clip.mesh[field])artMesh[field]=clip.mesh[field]!.map(f=>f.map(id=>ids.get(id)!) as [string,string,string]);
 const artPose:ArtOffsets=includePose?Object.fromEntries(Object.entries(clip.pose).map(([id,p])=>[ids.get(id)!,{x:p.x*sx,y:p.y*sy}])):{};
 // Scaled finite input can still overflow when dimensions differ drastically.
 readArtMesh(artMesh);readArtOffsets(artPose,artMesh);
 const next={...object,artMesh,artPose};
 const states=replaceArtStateMesh(artMesh,readStates(object.script)).states;
 return {...next,script:writeStates(object.script,states,next).script};
}

/** Same buffer for an entire mesh and an induced selected subgraph. */
export function holdArtSelection(object:RigObject,selected:ReadonlySet<string>):void {
 if(!object.artMesh)throw new Error('Нет артмеша для копирования.');
 const vertices=object.artMesh.vertices.filter(v=>selected.has(v.id));
 if(!vertices.length)throw new Error('Выберите точки.');
 const mesh:ArtDeformation={...object.artMesh,vertices,triangles:object.artMesh.triangles.filter(f=>f.every(id=>selected.has(id)))};
 if(mesh.manualEdges)mesh.manualEdges=mesh.manualEdges.filter(e=>e.every(id=>selected.has(id)));
 for(const key of ['manualFaces','excludedFaces'] as const)if(mesh[key])mesh[key]=mesh[key]!.filter(f=>f.every(id=>selected.has(id)));
 save({mesh,pose:Object.fromEntries(Object.entries(object.artPose??{}).filter(([id])=>selected.has(id))),width:object.width,height:object.height});
}
export function artClipCenter(clip:ArtMeshClip){
 const v=clip.mesh.vertices;if(!v.length)throw new Error('Буфер точек пуст.');
 return {x:(Math.min(...v.map(v=>v.rest.x))+Math.max(...v.map(v=>v.rest.x)))/2,y:(Math.min(...v.map(v=>v.rest.y))+Math.max(...v.map(v=>v.rest.y)))/2};
}
/** Append without touching existing IDs, state offsets, or topology. */
export function appendArtFragment(object:RigObject,source:ArtMeshClip,at:{x:number;y:number},transform?:(p:{x:number;y:number})=>{x:number;y:number},reuse?:(p:{x:number;y:number})=>boolean):{object:RigObject;ids:string[]}{
 const clip=copy(source),center=artClipCenter(clip),base=object.artMesh??{schema:1 as const,nextId:0,vertices:[],triangles:[]};
 let nextId=base.nextId;const ids=new Map<string,string>(),vertices=[...base.vertices],pose={...object.artPose};
 for(const v of clip.mesh.vertices){let p={x:v.rest.x+at.x-center.x,y:v.rest.y+at.y-center.y};if(transform)p=transform(p);
  const existing=reuse?.(p)?vertices.find(v=>Math.hypot(v.rest.x-p.x,v.rest.y-p.y)<1e-6):undefined;
  const id=existing?.id??`v${nextId++}`;ids.set(v.id,id);if(!existing)vertices.push({...v,id,rest:p,uv:{...v.uv}});
  if(!existing&&clip.pose[v.id]){const d=clip.pose[v.id];if(transform){const q=transform({x:v.rest.x+at.x-center.x+d.x,y:v.rest.y+at.y-center.y+d.y});pose[id]={x:q.x-p.x,y:q.y-p.y};}else pose[id]={...d};}
 }
 const mapFaces=(faces:string[][])=>faces.map(f=>f.map(id=>ids.get(id)!) as [string,string,string]).filter(f=>new Set(f).size===3);
 const mesh:ArtDeformation={...base,nextId,vertices,triangles:[...base.triangles,...mapFaces(clip.mesh.triangles)]};
 if(clip.mesh.manualEdges)mesh.manualEdges=[...base.manualEdges??[],...clip.mesh.manualEdges.map(e=>e.map(id=>ids.get(id)!) as [string,string]).filter(e=>e[0]!==e[1])];
 for(const key of ['manualFaces','excludedFaces'] as const)if(clip.mesh[key])mesh[key]=[...base[key]??[],...mapFaces(clip.mesh[key]!)];
 // Reflections can reuse on-axis faces/edges: normalize duplicate faces.
 const unique=(faces:[string,string,string][])=>[...new Map(faces.map(f=>[[...f].sort().join(':'),f])).values()];
 mesh.triangles=unique(mesh.triangles);for(const k of ['manualFaces','excludedFaces'] as const)if(mesh[k])mesh[k]=unique(mesh[k]!);
 if(mesh.manualEdges)mesh.manualEdges=[...new Map(mesh.manualEdges.map(e=>[[...e].sort().join(':'),e])).values()];
 readArtMesh(mesh);readArtOffsets(pose,mesh);
 return {object:{...object,artMesh:mesh,artPose:pose},ids:[...ids.values()]};
}
