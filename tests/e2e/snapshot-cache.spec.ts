import {test,expect} from '@playwright/test';
import {SnapshotCache} from '../../src/workspace/snapshotCache';
import {encodePanel,decodePanel} from '../../src/workspace/linkWire';
test('unchanged snapshots are suppressed while revisions and UI changes pass, and removed hosts can reconnect',()=>{
 const c=new SnapshotCache();expect(c.changed('panel:a',{epoch:1,ui:{}})).toBe(true);expect(c.changed('panel:a',{epoch:1,ui:{}})).toBe(false);
 expect(c.changed('panel:a',{epoch:2,ui:{}})).toBe(true);expect(c.changed('panel:a',{epoch:2,ui:{query:'x'}})).toBe(true);
 c.retain(new Set());expect(c.changed('panel:a',{epoch:2,ui:{query:'x'}})).toBe(true);
});
test('panel snapshots do not serialize live frames or rewind a streamed stable frame reference',()=>{
 const frameRef:any={current:{seq:100,huge:'x'.repeat(10000)}};
 const wire=encodePanel({frameRef},new Map());expect(JSON.stringify(wire)).not.toContain('huge');
 const refs=new Map(),first=decodePanel(wire,()=>{},0,refs);first.frameRef.current={seq:101};
 const second=decodePanel(wire,()=>{},0,refs);expect(second.frameRef).toBe(first.frameRef);expect(second.frameRef.current.seq).toBe(101);
});
test('identical panel payload bootstraps separately after moving to another host',async()=>{
 const {panelSnapshotKey}=await import('../../src/workspace/panelSnapshotKey');const cache=new SnapshotCache(),payload={panel:'a',view:'unchanged'};
 expect(cache.changed(panelSnapshotKey('first','a'),payload)).toBe(true);expect(cache.changed(panelSnapshotKey('first','a'),payload)).toBe(false);expect(cache.changed(panelSnapshotKey('second','a'),payload)).toBe(true);
 expect(panelSnapshotKey('a:b','c')).not.toBe(panelSnapshotKey('a','b:c'));
});
test('shared nested frame is serialized once and restored as the same immutable value',async()=>{
 const React=(await import('react')).default,{RightPanel}=await import('../../src/components/RightPanel'),{Inspector}=await import('../../src/components/Inspector');
 const frame={seq:42,objects:{example:{payload:'unique-frame-value'.repeat(50)}}};
 const view=React.createElement(RightPanel as any,{frame,inspector:React.createElement(Inspector as any,{frame})});const wire=encodePanel(view,new Map()),json=JSON.stringify(wire);
 expect(json.split('unique-frame-value').length-1).toBe(50);expect(json).toContain('"tag":"alias"');
 const decoded=decodePanel(wire,()=>{});expect(decoded.props.inspector.props.frame).toBe(decoded.props.frame);expect(decoded.props.frame).toEqual(frame);
 expect(()=>decodePanel({tag:'alias',path:'missing'},()=>{})).toThrow(/alias/);
});

test('shared immutable object list is serialized once across nested inspector',async()=>{
 const React=(await import('react')).default,{RightPanel}=await import('../../src/components/RightPanel'),{Inspector}=await import('../../src/components/Inspector');
 const objects=[{id:'a',script:'distinct-object-script'.repeat(100)}];const view=React.createElement(RightPanel as any,{objects,inspector:React.createElement(Inspector as any,{objects})});
 const wire=encodePanel(view,new Map());expect(JSON.stringify(wire).split('distinct-object-script').length-1).toBe(100);const decoded=decodePanel(wire,()=>{});expect(decoded.props.objects).toBe(decoded.props.inspector.props.objects);expect(decoded.props.objects).toEqual(objects);
});
test('linked panel structural snapshots exclude volatile frames while preserving ordinary RPC encoding',async()=>{
 const React=(await import('react')).default,{RightPanel}=await import('../../src/components/RightPanel'),{Inspector}=await import('../../src/components/Inspector'),{encodeLinkedPanel}=await import('../../src/workspace/linkWire');
 const make=(seq:number)=>{const frame={seq,objects:{example:{heavy:`secret-${seq}`}}};return React.createElement(RightPanel as any,{frame,inspector:React.createElement(Inspector as any,{frame})});};
 const first=encodeLinkedPanel(make(1),new Map()),second=encodeLinkedPanel(make(2),new Map());expect(first).toEqual(second);expect(JSON.stringify(first)).not.toContain('secret-');expect(JSON.stringify(first).match(/live-frame/g)).toHaveLength(2);
 expect(JSON.stringify(encodePanel(make(1),new Map()))).toContain('secret-1');
});
