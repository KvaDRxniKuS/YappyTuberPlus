import {test,expect} from '@playwright/test';
import {LinkedFrameOrder} from '../../src/workspace/linkedFrameOrder';

test('late frames cannot replace a newer visual frame from the same endpoint',()=>{
 const order=new LinkedFrameOrder();
 expect(order.accept('owner',1)).toBe(true);
 expect(order.accept('owner',3)).toBe(true);
 expect(order.accept('owner',2)).toBe(false);
 expect(order.accept('owner',3)).toBe(false);
 expect(order.accept('owner',4)).toBe(true);
});
test('new owner transport restarts sequence and retired transport cannot restore old frame',()=>{
 const order=new LinkedFrameOrder();
 expect(order.accept('old',500)).toBe(true);
 expect(order.accept('new',1)).toBe(true);
 expect(order.accept('old',501)).toBe(false);
 expect(order.accept('new',2)).toBe(true);
 expect(order.accept('third',1)).toBe(true);
 expect(order.accept('new',3)).toBe(false);
});
test('invalid sequences do not advance ordering; unsequenced legacy frames remain compatible',()=>{
 const order=new LinkedFrameOrder();
 for(const value of [null,0,-1,1.5,NaN,Infinity,Number.MAX_SAFE_INTEGER+1,'2'])expect(order.accept('one',value)).toBe(false);
 expect(order.accept('',1)).toBe(false);expect(order.accept('one',2)).toBe(true);
 expect(order.accept('one',undefined)).toBe(true);expect(order.accept('one',1)).toBe(false);
});
