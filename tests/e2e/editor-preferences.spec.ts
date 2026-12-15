import {test,expect} from '@playwright/test';
import {AUTOSAVE_MINUTES,readEditorPreferences} from '../../src/engine/editorPreferences';
test('file autosave, exit warning and motion default independently with validated settings',()=>{
 expect(readEditorPreferences(null)).toMatchObject({animations:true,animationMs:180,autosave:true,autosaveMinutes:5,warnUnsaved:true});
 expect(AUTOSAVE_MINUTES).toEqual([1,3,5,10,15,30,60]);expect(readEditorPreferences({autosave:false,warnUnsaved:false,animations:false,autosaveMinutes:2,animationMs:Infinity})).toMatchObject({animations:false,animationMs:180,autosave:false,autosaveMinutes:5,warnUnsaved:false});
});

test('per-type motion migrates legacy speed and validates independent toggles',()=>{const legacy=readEditorPreferences({animationMs:300});expect(legacy.motion.tabMove.ms).toBe(300);const split=readEditorPreferences({motion:{scroll:{enabled:false,ms:700},suggest:{enabled:true,ms:9000}}});expect(split.motion.scroll).toEqual({enabled:false,ms:700});expect(split.motion.suggest.ms).toBe(2000);expect(split.motion.tabSwitch.ms).toBe(180);});
