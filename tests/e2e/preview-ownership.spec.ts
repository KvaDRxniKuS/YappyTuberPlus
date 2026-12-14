import {test,expect} from '@playwright/test';
import {PreviewOwnership} from '../../src/workspace/previewOwnership';
test('only an explicit States interaction takes ownership and clearing does not restore an old pose',()=>{
 const p=new PreviewOwnership<number>();expect(p.update('first',1)).toBe(1);expect(p.update('second',2)).toBe(1);
 expect(p.claim('second')).toBe(2);expect(p.update('first',3)).toBe(2);
 expect(p.update('first',null)).toBe(2);expect(p.update('second',null)).toBeNull();expect(p.current).toBeNull();
});
