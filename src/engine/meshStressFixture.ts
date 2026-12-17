import {createEmptyPreset,rootScript} from '../data/demoPreset';
import {generateRegularArt} from './artDeformation';
import {makeLayer,writeStates} from './states';
import {DEFAULT_BASE,type RigObject,type RigPreset} from '../types';

/** Synthetic, deliberately uniform and intense load, not a VTuber model. */
export function meshStressFixture(images:string[]):RigPreset {
 if(images.length<1||images.length>256||images.some(image=>!image))throw new Error('Expected 1–256 images');
 const preset=createEmptyPreset(`Тест производительности — ${images.length}×100 вершин`);
 preset.canvas={width:1000,height:Math.ceil(images.length/10)*100};preset.runtime={fpsMode:'limited',fpsLimit:60};
 preset.objects=images.map((image,i)=>{
  const mesh=generateRegularArt(10,10,80,80);
  const points=Object.fromEntries(mesh.vertices.map((v,j)=>[v.id,[Number((Math.sin(j*.45+i*.12)*7).toFixed(3)),Number((Math.cos(j*.38+i*.16)*7).toFixed(3))] as [number,number]]));
  const object:RigObject={id:`detail_${i}`,name:`Деталь ${i+1}`,enabled:true,kind:'sprite',parentId:null,image,width:80,height:80,pivot:{x:.5,y:.5},base:{...DEFAULT_BASE,x:50+(i%10)*100,y:50+Math.floor(i/10)*100},script:rootScript(),artMesh:mesh,artPose:{}};
  const layer={...makeLayer(0,'stress_motion'),poses:[{at:0,pose:{}},{at:1,pose:{},points}]};
  object.script=writeStates(object.script,{layers:[layer]},object).script+'\nstress_motion = 0.5 + 0.5 * sin(time * 3)\n';
  return object;
 });
 return preset;
}
