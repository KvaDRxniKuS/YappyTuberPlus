import {useEffect,useLayoutEffect,useState} from 'react';
import {readEditorPreferences,MOTION_TYPES,type MotionType} from '../engine/editorPreferences';
const KEY='yappy.editor-preferences.v1';
function load(){try{return readEditorPreferences(JSON.parse(localStorage.getItem(KEY)??'null'));}catch{return readEditorPreferences(null);}}
/** Child hosts observe preferences, but never become writers of owner settings. */
export function useEditorPreferences(persist=true){
 const [preferences,setPreferences]=useState(load);
 useEffect(()=>{
  const storage=(event:StorageEvent)=>{if(event.storageArea===localStorage&&(event.key===KEY||event.key===null)){const next=load();setPreferences(old=>JSON.stringify(old)===JSON.stringify(next)?old:next);}};
  window.addEventListener('storage',storage);return()=>window.removeEventListener('storage',storage);
 },[]);
 useLayoutEffect(()=>{
  document.documentElement.dataset.editorMotion=preferences.animations?'on':'off';
  document.documentElement.style.setProperty('--editor-motion-duration',`${preferences.animationMs}ms`);
  for(const key of Object.keys(MOTION_TYPES) as MotionType[])document.documentElement.style.setProperty(`--editor-motion-${key}-duration`,`${preferences.animations&&preferences.motion[key].enabled?preferences.motion[key].ms:0}ms`);
  if(persist)try{localStorage.setItem(KEY,JSON.stringify(preferences));}catch{}
 },[preferences,persist]);
 return [preferences,setPreferences] as const;
}
