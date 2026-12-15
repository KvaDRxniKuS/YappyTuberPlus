import {test,expect} from '@playwright/test';
import {encodePanel,decodePanel,type WireCallbacks} from '../../src/workspace/linkWire';
test('linked callbacks preserve identity across visual snapshots and invoke current revision without retaining the wire tree',()=>{
 const calls:string[]=[],registry:WireCallbacks={current:path=>calls.push('old:'+path),values:new Map()};
 const wire=encodePanel({onChange:()=>{},nested:{onSelect:()=>{}}},new Map());
 const first=decodePanel(wire,registry.current,0,undefined,registry);registry.current=path=>calls.push('new:'+path);
 const second=decodePanel(wire,registry.current,0,undefined,registry);
 expect(first.onChange).toBe(second.onChange);expect(first.nested.onSelect).toBe(second.nested.onSelect);first.onChange();expect(calls).toEqual(['new:root.onChange']);expect(registry.values.size).toBe(2);
});
