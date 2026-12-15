import {useEffect,useLayoutEffect,useRef,useState} from 'react';
import {readEditorPreferences,motionEasing,MOTION_TYPES,type MotionType} from '../engine/editorPreferences';
const KEY='yappy.editor-preferences.v1';
function load(){try{return readEditorPreferences(JSON.parse(localStorage.getItem(KEY)??'null'));}catch{return readEditorPreferences(null);}}
/** Child hosts observe preferences, but never become writers of owner settings. */
export function useEditorPreferences(persist=true){
 const [preferences,setPreferences]=useState(load);
 const previousMotion=useRef(preferences.animations);
 useEffect(()=>{
  const storage=(event:StorageEvent)=>{if(event.storageArea===localStorage&&(event.key===KEY||event.key===null)){const next=load();setPreferences(old=>JSON.stringify(old)===JSON.stringify(next)?old:next);}};
  window.addEventListener('storage',storage);return()=>window.removeEventListener('storage',storage);
 },[]);
 useLayoutEffect(()=>{
  // Existing dialogs are not new openings when motion is re-enabled.
  if(!previousMotion.current&&preferences.animations)document.querySelectorAll('.dialog-backdrop,.overlay-dialog,.module-dialog').forEach(element=>element.classList.add('motion-no-enter'));
  previousMotion.current=preferences.animations;
  document.documentElement.dataset.editorMotion=preferences.animations?'on':'off';
  document.documentElement.style.setProperty('--editor-motion-duration',`${preferences.animationMs}ms`);
  for(const key of Object.keys(MOTION_TYPES) as MotionType[]){const motion=preferences.motion[key];document.documentElement.style.setProperty(`--editor-motion-${key}-duration`,`${preferences.animations&&motion.enabled?motion.ms:0}ms`);document.documentElement.style.setProperty(`--editor-motion-${key}-easing`,motionEasing(motion.curve,motion.power));document.documentElement.style.setProperty(`--editor-motion-${key}-curve`,motion.curve);document.documentElement.style.setProperty(`--editor-motion-${key}-power`,String(motion.power));}
  if(persist)try{localStorage.setItem(KEY,JSON.stringify(preferences));}catch{}
 },[preferences,persist]);
 return [preferences,setPreferences] as const;
}
