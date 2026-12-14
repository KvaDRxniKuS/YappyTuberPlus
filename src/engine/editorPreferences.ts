export const AUTOSAVE_MINUTES=[1,3,5,10,15,30,60] as const;
export interface EditorPreferences {animations:boolean;animationMs:number;autosave:boolean;autosaveMinutes:number;warnUnsaved:boolean}
export const DEFAULT_EDITOR_PREFERENCES:EditorPreferences={animations:true,animationMs:180,autosave:true,autosaveMinutes:5,warnUnsaved:true};
export function readEditorPreferences(raw:unknown):EditorPreferences{
 const v=(raw&&typeof raw==='object'?raw:{}) as Partial<EditorPreferences>;
 return {animations:typeof v.animations==='boolean'?v.animations:true,animationMs:typeof v.animationMs==='number'&&Number.isFinite(v.animationMs)?Math.max(50,Math.min(500,v.animationMs)):180,autosave:typeof v.autosave==='boolean'?v.autosave:true,autosaveMinutes:AUTOSAVE_MINUTES.includes(v.autosaveMinutes as any)?v.autosaveMinutes!:5,warnUnsaved:typeof v.warnUnsaved==='boolean'?v.warnUnsaved:true};
}
