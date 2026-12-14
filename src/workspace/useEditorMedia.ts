import {useEffect,type RefObject} from 'react';
import type {RigPreset,RigFrame} from '../types';
import {MediaAssets} from '../render/media';
import {resolveObjectData} from '../engine/objectData';
import {onFrameProduced} from '../engine/frameSignal';
/** Audio belongs to the owner, never to the lifetime/number of visible scenes. */
export function useEditorMedia(preset:RefObject<RigPreset>,frame:RefObject<RigFrame|null>){useEffect(()=>{const media=new MediaAssets();const sync=()=>media.sync(resolveObjectData(preset.current,frame.current),frame.current);sync();const stop=onFrameProduced(sync);return()=>{stop();media.dispose();};},[preset,frame]);}
