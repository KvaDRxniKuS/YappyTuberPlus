import {test,expect} from '@playwright/test';
import {AUTOSAVE_MINUTES,readEditorPreferences} from '../../src/engine/editorPreferences';
test('file autosave, exit warning and motion default independently with validated settings',()=>{
 expect(readEditorPreferences(null)).toMatchObject({animations:true,animationMs:180,autosave:true,autosaveMinutes:5,warnUnsaved:true});
 expect(AUTOSAVE_MINUTES).toEqual([1,3,5,10,15,30,60]);expect(readEditorPreferences({autosave:false,warnUnsaved:false,animations:false,autosaveMinutes:2,animationMs:Infinity})).toMatchObject({animations:false,animationMs:180,autosave:false,autosaveMinutes:5,warnUnsaved:false});
});

test('per-type motion migrates legacy speed and validates independent toggles',()=>{const legacy=readEditorPreferences({animationMs:300});expect(legacy.motion.tabMove.ms).toBe(300);const split=readEditorPreferences({motion:{scroll:{enabled:false,ms:700},suggest:{enabled:true,ms:9000}}});expect(split.motion.scroll).toEqual({enabled:false,ms:700,curve:'in-out',power:3});expect(split.motion.suggest.ms).toBe(2000);expect(split.motion.tabSwitch.ms).toBe(180);});

test('power curves migrate safely and agree at their endpoints and midpoint',async()=>{
 const {motionProgress,motionEasing}=await import('../../src/engine/editorPreferences');
 const prefs=readEditorPreferences({motion:{tabMove:{enabled:true,ms:200,curve:'out',power:5},scroll:{enabled:true,ms:100,curve:'invalid',power:99}}});
 expect(prefs.motion.tabMove).toMatchObject({curve:'out',power:5});expect(prefs.motion.scroll).toMatchObject({curve:'in-out',power:3});
 for(const curve of ['linear','in','out','in-out'] as const)for(const power of [2,3,4,5]){expect(motionProgress(0,curve,power)).toBe(0);expect(motionProgress(1,curve,power)).toBe(1);expect(motionEasing(curve,power)).toBeTruthy();}
 expect(motionProgress(.5,'in-out',5)).toBe(.5);expect(motionProgress(.5,'in',3)).toBe(.125);expect(motionProgress(.5,'out',3)).toBe(.875);
});
test('tab transition preference migrates legacy to fading and rejects unknown modes',()=>{
 expect(readEditorPreferences({}).tabTransition).toBe('fading');expect(readEditorPreferences({tabTransition:'swipe'}).tabTransition).toBe('swipe');expect(readEditorPreferences({tabTransition:'unexpected'}).tabTransition).toBe('fading');
});

test('assistant server settings validate and migrate without touching project settings',()=>{
 expect(readEditorPreferences({}).assistantConnection).toEqual({address:'127.0.0.1',port:1234,model:''});
 expect(readEditorPreferences({assistantConnection:{address:'192.168.1.5',port:5000,model:'local'}}).assistantConnection).toEqual({address:'192.168.1.5',port:5000,model:'local'});
 expect(readEditorPreferences({assistantConnection:{address:'http://name:secret@server',port:5000,model:'x'}}).assistantConnection).toEqual({address:'127.0.0.1',port:1234,model:''});
});
