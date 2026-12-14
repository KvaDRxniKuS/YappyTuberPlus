import {useEffect,useRef,type RefObject} from 'react';
import type {RigPreset,RigFrame} from '../types';
import {sceneSampler} from '../render/sceneSample';
import {drawRig,SpriteAssets} from '../render/rigCanvas';
import {MediaAssets,MaskMedia} from '../render/media';
import {resolveObjectData} from '../engine/objectData';
import {applyColors,type ColorField,type Rgba} from '../render/color';
import type {TextChannel} from '../render/text';
import {onAssetsChanged} from '../engine/assets';
/** On-request capture continues even when every Scene tab is hidden or detached. */
export function useEditorSceneSample(preset:RefObject<RigPreset>,frame:RefObject<RigFrame|null>,colors:Record<string,Partial<Record<ColorField,Rgba>>>,texts:TextChannel){
 const latest=useRef({colors,texts});latest.current={colors,texts};
 useEffect(()=>{const sprites=new SpriteAssets(),media=new MediaAssets({visualOnly:true}),masks=new MaskMedia();const sample=()=>{if(!sceneSampler.wanted)return;const current=preset.current,values=frame.current,resolved=resolveObjectData(current,values);sprites.sync(current.objects);media.sync(resolved,values);masks.sync(current.objects.flatMap(o=>o.mask?.kind==='file'&&o.mask.file?[o.mask.file]:[]));const probe=sceneSampler.prepare(current.canvas.width,current.canvas.height);if(!probe)return;const shown=applyColors(resolved,latest.current.colors);drawRig(probe.ctx,shown,values,sprites,{placeholders:false,lineScale:1,media,maskMedia:masks,texts:latest.current.texts,environment:shown.environment});sceneSampler.commit();};const stop=sceneSampler.onRequest(sample),stopAssets=onAssetsChanged(sample);return()=>{stop();stopAssets();sprites.dispose();media.dispose();masks.dispose();sceneSampler.reset();};},[preset,frame]);
}
