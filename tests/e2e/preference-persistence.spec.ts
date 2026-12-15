import {test,expect} from '@playwright/test';
import {preferenceWriter,preferencesForHydration} from '../../src/workspace/preferencePersistence';
test('native hydration never overwrites edits made during the read and rejects malformed files',()=>{
 expect(preferencesForHydration('old','edited','{"animations":false}')).toBeNull();expect(preferencesForHydration('old','old',null)).toBeNull();expect(preferencesForHydration('old','old','{"animations":false}')).toEqual({animations:false});expect(()=>preferencesForHydration('old','old','[]')).toThrow();expect(()=>preferencesForHydration('old','old','not-json')).toThrow();
});
test('slow native writes serialize and coalesce newer settings',async()=>{
 const written:string[]=[],errors:unknown[]=[];let release!:()=>void;const blocked=new Promise<void>(resolve=>release=resolve);
 const writer=preferenceWriter(async value=>{written.push(value);if(value==='first')await blocked;},e=>errors.push(e));writer.put('first');writer.put('second');writer.put('last');expect(written).toEqual(['first']);release();await expect.poll(()=>written).toEqual(['first','last']);expect(errors).toEqual([]);writer.close();
});
