import {test,expect} from '@playwright/test';
import {commandMatches,writeCommandBinding,readCommandBindings} from '../../src/engine/commandBindings';
test('app command rebinding persists physical modifiers and rejects collisions',()=>{
 const data=new Map<string,string>();(globalThis as any).localStorage={getItem:(k:string)=>data.get(k)??null,setItem:(k:string,v:string)=>data.set(k,v)};
 const key=(code:string,ctrlKey=false,shiftKey=false)=>({code,ctrlKey,shiftKey,metaKey:false,altKey:false} as KeyboardEvent);
 expect(commandMatches('save',key('KeyS',true))).toBe(true);writeCommandBinding('save',key('KeyQ',true));expect(commandMatches('save',key('KeyS',true))).toBe(false);expect(commandMatches('save',key('KeyQ',true))).toBe(true);expect(readCommandBindings().save).toBe('Mod+KeyQ');expect(()=>writeCommandBinding('saveAs',key('KeyQ',true))).toThrow();expect(()=>writeCommandBinding('save',key('KeyV'))).toThrow();
});
