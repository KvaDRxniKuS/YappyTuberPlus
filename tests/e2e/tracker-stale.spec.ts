import {test,expect} from '@playwright/test';
import {ExternalSourceHost} from '../../src/modules/sources';
import {readExternalSource} from '../../src/modules/external';

const mapping=[{input:'jaw',path:'$.arkit.jawOpen',min:0,max:1}];
test('tracker resets frozen and silent values, ignores timestamps and resumes on changed data',()=>{
 let now=10000;const old=Date.now;Date.now=()=>now;
 try{
  const host=new ExternalSourceHost();const source=readExternalSource({source:{transport:'vtuberstudio',mapping}});expect(source.trackerStaleMs).toBe(3000);
  host.sync([{name:'face',source}]);const entry=(host as any).entries.get('face');
  const send=(jaw:number)=> (host as any).ingest(entry,JSON.stringify({Timestamp:now,BlendShapes:[{k:'JawOpen',v:jaw}]}));
  send(.6);expect(host.values('face').jaw).toBe(.6);now+=2000;send(.6);expect(host.values('face').jaw).toBe(.6);now+=1000;send(.6);
  expect(host.values('face').jaw).toBe(0);expect(host.status('face').message).toContain('входы сброшены');expect(host.previews().face).toEqual({});
  now+=100;send(.6);expect(host.values('face').jaw).toBe(0);send(.7);expect(host.values('face').jaw).toBe(.7);expect(host.previews().face['arkit.jawOpen']).toBe(.7);
  now+=3001;expect(host.values('face').jaw).toBe(0);send(.4);expect(host.values('face').jaw).toBe(.4);host.dispose();
 }finally{Date.now=old;}
});

test('timeout zero disables reset; other source types retain their existing behavior',()=>{
 let now=10000;const old=Date.now;Date.now=()=>now;
 try{
  const host=new ExternalSourceHost();const tracker=readExternalSource({source:{transport:'ifacialmocap',mapping,trackerStaleMs:0}});const other=readExternalSource({source:{transport:'ws',url:'',mapping:[{input:'value',path:'$.value'}],trackerStaleMs:50}});
  host.sync([{name:'face',source:tracker},{name:'other',source:other}]);const entries=(host as any).entries;
  (host as any).ingest(entries.get('face'),'jawOpen-60|');(host as any).ingest(entries.get('other'),JSON.stringify({value:.8}));now+=10000;
  expect(host.values('face').jaw).toBe(.6);expect(host.values('other').value).toBe(.8);host.dispose();
 }finally{Date.now=old;}
});

test('timeout settings are normalized with safe defaults and limits',()=>{
 const config=(value:unknown)=>readExternalSource({source:{transport:'ifacialmocap',mapping,trackerStaleMs:value}}).trackerStaleMs;
 expect(config(undefined)).toBe(3000);expect(config(0)).toBe(0);expect(config(-1)).toBe(0);expect(config(900000)).toBe(600000);expect(config('invalid')).toBe(3000);
});
