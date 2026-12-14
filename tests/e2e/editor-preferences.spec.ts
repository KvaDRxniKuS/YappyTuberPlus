import {test,expect} from '@playwright/test';
import {AUTOSAVE_MINUTES,readEditorPreferences} from '../../src/engine/editorPreferences';
test('file autosave, exit warning and motion default independently with validated settings',()=>{
 expect(readEditorPreferences(null)).toEqual({animations:true,animationMs:180,autosave:true,autosaveMinutes:5,warnUnsaved:true});
 expect(AUTOSAVE_MINUTES).toEqual([1,3,5,10,15,30,60]);expect(readEditorPreferences({autosave:false,warnUnsaved:false,animations:false,autosaveMinutes:2,animationMs:Infinity})).toEqual({animations:false,animationMs:180,autosave:false,autosaveMinutes:5,warnUnsaved:false});
});
