import {test,expect} from '@playwright/test';
import {resizeDockDivider} from '../../src/engine/dockResize';
import {projectDockLeaves} from '../../src/engine/dockProjection';
import type {DockNode} from '../../src/engine/workspace';
const leaf=(id:string):DockNode=>({id,type:'tabs',tabs:[id],active:id});
for(const axis of ['row','column'] as const)test(`moving ${axis} divider preserves non-touching nested borders in pixel space`,()=>{
 const root:DockNode={id:'root',type:'split',axis,ratio:.5,first:{id:'a',type:'split',axis,ratio:.5,first:leaf('a1'),second:leaf('a2')},second:{id:'b',type:'split',axis,ratio:.5,first:leaf('b1'),second:leaf('b2')}};
 const rect={left:0,top:0,width:1000,height:1000},before=projectDockLeaves(root,rect),next=resizeDockDivider(root,'root',.6,1000),after=projectDockLeaves(next,rect);
 const size=axis==='row'?'width':'height',position=axis==='row'?'left':'top';
 expect(after.get('a1')![size]).toBeCloseTo(before.get('a1')![size]);expect(after.get('b2')![position]).toBeCloseTo(before.get('b2')![position]);
 expect(after.get('a2')![size]).toBeGreaterThan(before.get('a2')![size]);expect(after.get('b1')![size]).toBeLessThan(before.get('b1')![size]);
 for(const r of projectDockLeaves(resizeDockDivider(root,'root',.99,1000),rect).values())expect(r[size]).toBeGreaterThanOrEqual(48-1e-6);
});
