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
