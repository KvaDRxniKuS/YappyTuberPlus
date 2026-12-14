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
