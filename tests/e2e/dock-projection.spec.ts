import {test,expect} from '@playwright/test';
import {projectDockDrop,projectDockLeaves} from '../../src/engine/dockProjection';
import {defaultWorkspace,moveWorkspacePanel,type Workspace} from '../../src/engine/workspace';
test('preview projects the actual post-collapse subtree instead of the whole window',()=>{
 const w=defaultWorkspace();w.root={id:'all',type:'split',axis:'row',ratio:.3,first:{id:'params',type:'tabs',tabs:['parameters'],active:'parameters'},second:{id:'pair',type:'split',axis:'row',ratio:.5,first:{id:'objs',type:'tabs',tabs:['objects'],active:'objects'},second:{id:'script',type:'tabs',tabs:['object'],active:'object'}}};
 const rect={left:0,top:0,width:1000,height:700};const preview=projectDockDrop(w,{source:null,panel:'object'},null,'pair','bottom',rect);
 expect(preview).toEqual(projectDockLeaves(moveWorkspacePanel(w,'object',null,'pair','bottom').root,rect).get('object'));expect(preview!.left).toBeGreaterThan(290);expect(preview!.height).toBe(346);
});
test('incoming linked tab preview matches insertion and self-drops produce no preview',()=>{
 const w=defaultWorkspace(),rect={left:0,top:0,width:1000,height:700};
 expect(projectDockDrop(w,{source:null,panel:'scene'},null,'view','center',rect)).toBeNull();
 const incoming=projectDockDrop(w,{source:'other',panel:'outside'},'local','details','left',rect);expect(incoming!.width).toBeGreaterThan(0);expect(incoming!.width).toBeLessThan(200);
});
test('split hit areas and rendered polygons agree across corners and sizes',async()=>{
 const {dockSplitRegions,dockSplitTarget}=await import('../../src/engine/dockProjection');
 const inside=(points:number[][],x:number,y:number)=>{let result=false;for(let i=0,j=points.length-1;i<points.length;j=i++){const [xi,yi]=points[i],[xj,yj]=points[j];if((yi>y)!==(yj>y)&&x<(xj-xi)*(y-yi)/(yj-yi)+xi)result=!result;}return result;};
 for(const [width,height] of [[1000,400],[50,700],[10,10]])for(let i=1;i<40;i++)for(let j=1;j<40;j++){
  const x=(i+.137)/41,y=(j+.293)/41,rect={left:10,top:20,width,height};const hit=dockSplitTarget(rect,10+x*width,20+y*height);const drawn=dockSplitRegions().filter(r=>inside(r.points,x,y)).map(r=>r.edge);
  expect(drawn).toEqual(hit?[hit]:[]);
 }
 expect(dockSplitTarget({left:0,top:0,width:0,height:10},0,1)).toBeNull();
});
test('tab insertion respects midpoints, gaps, unequal widths, scroll offsets and end proximity',async()=>{
 const {dockTabInsertion}=await import('../../src/engine/dockProjection');const tabs=[{id:'a',left:-45,right:25},{id:'b',left:29,right:139},{id:'c',left:143,right:183}];
 expect(dockTabInsertion(tabs,-46)).toEqual({before:'a'});expect(dockTabInsertion(tabs,27)).toEqual({before:'b'});expect(dockTabInsertion(tabs,140)).toEqual({before:'c'});expect(dockTabInsertion(tabs,190)).toEqual({});expect(dockTabInsertion(tabs,210)).toBeNull();expect(dockTabInsertion(tabs,-70)).toBeNull();expect(dockTabInsertion([],0)).toBeNull();
});
test('outer band geometry matches hit-testing on wide narrow and small windows',async()=>{
 const {dockOuterRegions,dockOuterTarget}=await import('../../src/engine/dockProjection');
 const inside=(points:number[][],x:number,y:number)=>{let result=false;for(let i=0,j=points.length-1;i<points.length;j=i++){const [xi,yi]=points[i],[xj,yj]=points[j];if((yi>y)!==(yj>y)&&x<(xj-xi)*(y-yi)/(yj-yi)+xi)result=!result;}return result;};
 for(const [width,height] of [[1000,400],[50,700],[10,10]])for(let i=0;i<45;i++)for(let j=0;j<45;j++){
  const x=(i+.173)*width/45,y=(j+.347)*height/45,hit=dockOuterTarget({left:10,top:20,width,height},10+x,20+y),drawn=dockOuterRegions(width,height).filter(r=>inside(r.points,x,y)).map(r=>r.edge);expect(drawn).toEqual(hit?[hit]:[]);
 }
 expect(dockOuterTarget({left:0,top:0,width:100,height:200},21,100)).toBe('left');expect(dockOuterTarget({left:0,top:0,width:100,height:200},23,100)).toBeNull();
});
