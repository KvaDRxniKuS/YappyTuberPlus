import {test,expect} from '@playwright/test';
import {browserAssetFiles,missingBrowserAssetIds,restoreBrowserPresetAssets,browserMissingOwners} from '../../src/engine/browserPresetAssets';
import {assetUrl,assetMissing,markAssetMissing,retainAssetUrls} from '../../src/engine/assets';
import {createEmptyPreset} from '../../src/data/demoPreset';
import {makeSprite} from '../../src/engine/preset';
const file=(path:string,contents:string,type='application/octet-stream')=>{
 const f=new File([contents],path.split('/').at(-1)!,{type});Object.defineProperty(f,'webkitRelativePath',{value:path});return f;
};
const manifest=(base:string,entries:unknown[])=>file(`${base}/index.json`,JSON.stringify({version:1,assets:entries}),'application/json');
const entry=(id='sprite',name='sprite.png')=>({id,file:name,name:'Original.png',mime:'image/png',size:3});
test('reads native sidecar from model parent folder or directly selected assets folder',async()=>{
 for(const base of ['Model/Model.yappy.assets','Model.yappy.assets']){
  const files=[manifest(base,[entry()]),file(`${base}/sprite.png`,'png')];
  const result=await browserAssetFiles(new Set(['sprite']),files);expect(result).toHaveLength(1);expect(result[0]).toMatchObject({id:'sprite',name:'Original.png',mime:'image/png'});
 }
});
test('only manifest IDs needed by this model are restored, never arbitrary paths',async()=>{
 const files=[manifest('model.assets',[entry('sprite','../secret.png'),entry('other','other.png'),entry('badsize','bad.png')]),file('secret.png','png'),file('model.assets/other.png','png'),file('model.assets/bad.png','too long')];
 expect(await browserAssetFiles(new Set(['sprite','badsize']),files)).toEqual([]);
 expect(await browserAssetFiles(new Set(['sprite']),[file('x/index.json','not json')])).toEqual([]);
});
test('missing sidecar is detected before opening instead of silently showing placeholders',async()=>{
 const p=createEmptyPreset('browser');p.objects=[makeSprite('obj','Tail','asset:browser-missing',20,20,0,0)];
 expect(await missingBrowserAssetIds(p)).toEqual(['browser-missing']);expect(browserMissingOwners(p,['browser-missing'])).toEqual(['Tail']);
});
test('restores original asset IDs, clears missing status and emits usable blob URLs',async()=>{
 const p=createEmptyPreset('browser');p.objects=[makeSprite('obj','Tail','asset:browser-restored',20,20,0,0)];
 retainAssetUrls([]);markAssetMissing('browser-restored','missing');
 const files=[manifest('test.assets',[entry('browser-restored')]),file('test.assets/sprite.png','png')];
 expect(await restoreBrowserPresetAssets(p,files)).toBe(1);
 expect(assetUrl('asset:browser-restored')).toMatch(/^blob:/);
 expect(assetMissing('asset:browser-restored')).toBe(false);
 expect(await missingBrowserAssetIds(p)).toEqual([]);
 retainAssetUrls([]);
});
