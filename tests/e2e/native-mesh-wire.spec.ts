import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {decodeNativeMeshFrame,NativeMeshFrameReceiver} from '../../src/engine/nativeMeshWire';
const f=JSON.parse(readFileSync('tests/fixtures/native-mesh-wire.json','utf8'));
const session=Uint8Array.from(f.session);
const bytes=()=>Uint8Array.from(Buffer.from(f.hex,'hex'));
test('Rust wire fixture decodes full frame for matching scene revision',()=>{
 const source=bytes(),result=decodeNativeMeshFrame(source,session,123n,[2,0,1]);
 expect(result.meshes.map(m=>[...m])).toEqual([[1.25,-2.5,0,3],[],[-12,9.75]]);source.fill(0);expect([...result.meshes[0]]).toEqual([1.25,-2.5,0,3]);
 const padded=new Uint8Array(f.hex.length/2+4);padded.set(bytes(),2);expect(decodeNativeMeshFrame(padded.subarray(2,-2),session,123n,[2,0,1]).meshes.length).toBe(3);
});
test('mesh frames reject stale revision, bad counts, truncation and non-finite values atomically',()=>{
 expect(()=>decodeNativeMeshFrame(bytes(),new Uint8Array(16),123n,[2,0,1])).toThrow(/session/);
 expect(()=>decodeNativeMeshFrame(bytes(),session,124n,[2,0,1])).toThrow(/Stale/);
 expect(()=>decodeNativeMeshFrame(bytes(),session,123n,[2,1,0])).toThrow(/mismatch/);
 const original=bytes();for(let length=0;length<original.length;length++)expect(()=>decodeNativeMeshFrame(original.subarray(0,length),session,123n,[2,0,1])).toThrow();
 const excess=new Uint8Array(original.length+1);excess.set(original);expect(()=>decodeNativeMeshFrame(excess,session,123n,[2,0,1])).toThrow(/Trailing/);
 const bad=bytes();new DataView(bad.buffer).setFloat64(44,NaN,true);expect(()=>decodeNativeMeshFrame(bad,session,123n,[2,0,1])).toThrow(/Non-finite/);
});
test('empty scene and thousands of objects require no hard coded object limit',()=>{
 const n=1500,raw=new Uint8Array(40+n*4),view=new DataView(raw.buffer);raw.set([0x59,0x4d,0x46,0x31]);view.setBigUint64(20,2n,true);view.setBigUint64(28,1n,true);view.setUint32(36,n,true);
 expect(decodeNativeMeshFrame(raw,new Uint8Array(16),2n,Array(n).fill(0)).meshes).toHaveLength(n);
});

test('receiver accepts only newer complete visual frames within its session and revision',()=>{
 const receiver=new NativeMeshFrameReceiver(session,123n,[2,0,1]);
 expect(receiver.accept(bytes())).not.toBeNull();expect(receiver.accept(bytes())).toBeNull();
 const next=bytes();new DataView(next.buffer).setBigUint64(28,10n,true);
 const malformed=next.slice();new DataView(malformed.buffer).setFloat64(44,Infinity,true);
 expect(()=>receiver.accept(malformed)).toThrow(/Non-finite/);expect(receiver.accept(next)).not.toBeNull();
 expect(receiver.accept(bytes())).toBeNull();
 const stale=next.slice();new DataView(stale.buffer).setBigUint64(20,122n,true);expect(()=>receiver.accept(stale)).toThrow(/Stale/);
});
