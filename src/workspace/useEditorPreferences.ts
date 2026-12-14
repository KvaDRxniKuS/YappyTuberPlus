import {useEffect,useState} from 'react';
import {readEditorPreferences} from '../engine/editorPreferences';
export function useEditorPreferences(){
 const [preferences,setPreferences]=useState(()=>{try{return readEditorPreferences(JSON.parse(localStorage.getItem('yappy.editor-preferences.v1')??'null'));}catch{return readEditorPreferences(null);}});
 useEffect(()=>{const apply=()=>{document.documentElement.dataset.editorMotion=preferences.animations?'on':'off';document.documentElement.style.setProperty('--editor-motion-duration',`${preferences.animationMs}ms`);};apply();try{localStorage.setItem('yappy.editor-preferences.v1',JSON.stringify(preferences));}catch{}},[preferences]);
 return [preferences,setPreferences] as const;
}
