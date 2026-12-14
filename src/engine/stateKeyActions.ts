import {mirrorStateBindings,readStates,makeLayer,STATES_META,type Pose} from "./states";
import type {ArtDeformation} from "./artDeformation";
import {artSymmetryPairs,reflectArtVector} from "./artMeshSymmetry";
export function mirrorStateKey(key:Pose,mesh:ArtDeformation|undefined,width:number,height:number,angle:number):Pose{
 const pose={...key.pose},delta=reflectArtVector({x:pose.x??0,y:pose.y??0},angle);
 if(pose.x!==undefined||pose.y!==undefined){pose.x=delta.x;pose.y=delta.y;}
 for(const name of ["rotation","skewX","skewY"] as const)if(pose[name]!==undefined)pose[name]=-pose[name]!;
 const pairs=mesh?artSymmetryPairs(mesh,{angle,center:{x:width/2,y:height/2}}):new Map<string,string>();
 const points=key.points?Object.fromEntries(Object.entries(key.points).map(([id,p])=>{const v=reflectArtVector({x:p[0],y:p[1]},angle);return [pairs.get(id)??id,[v.x,v.y] as [number,number]];})):undefined;
 const rx=reflectArtVector({x:1,y:0},angle),ry=reflectArtVector({x:0,y:1},angle);
 return {...key,pose,points,bindings:mirrorStateBindings(key,rx.x,ry.x,rx.y,ry.y)};
}
export function pasteStateKey(source:Pose,target:Pose):Pose{
 return {...structuredClone(source),at:target.at,weight:target.weight};
}
let held:Pose|null=null;
const CLIP_KEY='yappytuberplus.state-key.clip.v1';
function validate(value:unknown):Pose|null{if(!value||typeof value!=='object')return null;const p=value as Pose;if(!Number.isFinite(p.at)||!p.pose||typeof p.pose!=='object')return null;return readStates(STATES_META+JSON.stringify({layers:[{...makeLayer(0),poses:[p]}]})).layers[0]?.poses[0]??null;}
export const copyStateKey=(pose:Pose)=>{held=validate(pose);if(!held)return;try{localStorage.setItem(CLIP_KEY,JSON.stringify(held));}catch{}};
export const heldStateKey=()=>{try{const raw=localStorage.getItem(CLIP_KEY);if(raw){const next=validate(JSON.parse(raw));if(next)held=next;}}catch{}return held?structuredClone(held):null;};
