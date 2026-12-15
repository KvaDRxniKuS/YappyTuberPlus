import {test,expect} from '@playwright/test';
import {defaultWorkspace} from '../../src/engine/workspace';
import {rememberWorkspaceTest,readWorkspaceBeforeTest,completeWorkspaceTest} from '../../src/workspace/workspaceStressRecovery';
test('restart recovery is repeatable and only consumed after restored layout is durable',()=>{
 const data=new Map<string,string>();const storage={getItem:(key:string)=>data.get(key)??null,setItem:(key:string,value:string)=>data.set(key,value),removeItem:(key:string)=>data.delete(key)} as Storage;
 const original=defaultWorkspace();rememberWorkspaceTest(original,storage);expect(readWorkspaceBeforeTest(storage)).toEqual(original);expect(readWorkspaceBeforeTest(storage)).toEqual(original);
 const failing={...storage,setItem:()=>{throw new Error('quota');}};expect(()=>completeWorkspaceTest(original,failing)).toThrow('quota');expect(readWorkspaceBeforeTest(storage)).toEqual(original);
 completeWorkspaceTest(original,storage);expect(readWorkspaceBeforeTest(storage)).toBeNull();expect(JSON.parse(data.get('yappytuberplus.workspace.v1')!)).toEqual(original);
 expect(()=>rememberWorkspaceTest(original,failing)).toThrow();
});
