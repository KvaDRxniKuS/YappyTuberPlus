import {useEffect,useState} from 'react';
import {readWorkspaceProfiles,trackWorkspaceProfile} from '../engine/workspaceProfiles';
import type {Workspace} from '../engine/workspace';
export function useWorkspaceProfiles(value:Workspace,enabled:boolean){
 const [book,setBook]=useState(()=>{try{return readWorkspaceProfiles(JSON.parse(localStorage.getItem('yappy.workspace-profiles.v2')??'null'));}catch{return readWorkspaceProfiles(null);}});
 useEffect(()=>{if(enabled)setBook(previous=>trackWorkspaceProfile(previous,value));},[value,enabled]);
 useEffect(()=>{if(enabled)try{localStorage.setItem('yappy.workspace-profiles.v2',JSON.stringify(book));}catch{}},[book,enabled]);
 return [book,setBook] as const;
}
