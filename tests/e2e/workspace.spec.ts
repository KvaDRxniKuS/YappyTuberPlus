import {test,expect} from '@playwright/test';
import {defaultWorkspace,dockLeaves,findDock,moveWorkspacePanel,moveWorkspaceNode,moveWorkspaceGroup,readWorkspace,dockTarget} from '../../src/engine/workspace';
test('standard workspace has every panel exactly once',()=>{const w=defaultWorkspace();expect(new Set(dockLeaves(w.root).flatMap(l=>l.tabs)).size).toBe(w.panels.length);expect(readWorkspace(w)).toEqual(w);});
test('inner splitting and outer splitting target distinct levels',()=>{let w=moveWorkspacePanel(defaultWorkspace(),'object',null,'view','bottom');expect(findDock(w.root,'view')?.type).toBe('tabs');expect(w.root?.type).toBe('split');w=moveWorkspacePanel(w,'objects',null,'root','top');expect(w.root?.type==='split'&&w.root.axis).toBe('column');expect(dockLeaves(w.root)[0].tabs).toEqual(['objects']);});
test('native hosts contain independent trees and redock without losing siblings',()=>{let w=moveWorkspacePanel(defaultWorkspace(),'object','host',null,'center');w=moveWorkspacePanel(w,'states','host',w.detached.host!.id,'bottom');expect(dockLeaves(w.detached.host).length).toBe(2);w=moveWorkspacePanel(w,'object',null,'details','center');expect(dockLeaves(w.detached.host).flatMap(l=>l.tabs)).toEqual(['states']);w=moveWorkspaceGroup(w,'host',null,'view','right');expect(w.panels.every(p=>!p.window)).toBe(true);expect(dockLeaves(w.root).flatMap(l=>l.tabs)).toContain('states');});
test('whole subtree move preserves its internal structure',()=>{let w=defaultWorkspace();w=moveWorkspaceNode(w,null,'main','host',null,'center');expect(w.detached.host?.id).toBe('main');w=moveWorkspaceGroup(w,'host',null,'tree','right');expect(findDock(w.root,'main')?.type).toBe('split');});
test('self or missing target is a no-op',()=>{const w=defaultWorkspace();expect(moveWorkspaceNode(w,null,'root',null,'view','left')).toBe(w);expect(moveWorkspacePanel(w,'scene',null,'missing','center')).toBe(w);});
test('layout decoding bounds hostile nesting and repairs open window membership',()=>{const w=defaultWorkspace();w.panels[0]={...w.panels[0],host:'other',window:'open'};const value=readWorkspace({...w,root:{id:'bad',type:'tabs',tabs:['scene','scene','missing'],active:'missing'}});expect(dockLeaves(value.root)[0].tabs).toEqual(['scene']);expect(dockLeaves(value.detached.other)[0].tabs).toEqual(['objects']);let deep:any={id:'leaf',type:'tabs',tabs:['scene'],active:'scene'};for(let i=0;i<1000;i++)deep={id:String(i),type:'split',axis:'row',first:deep,second:null};expect(()=>readWorkspace({...w,root:deep})).not.toThrow();});
test('drop targets use nearest edge and center',()=>{const r={left:0,top:0,width:200,height:100};expect(dockTarget(r,100,50)).toBe('center');expect(dockTarget(r,100,2)).toBe('top');expect(dockTarget(r,199,50)).toBe('right');});
test('dropping beside a collapsed source ancestor stays within that ancestor, not the whole workspace',()=>{
 const w=defaultWorkspace();w.root={id:'all',type:'split',axis:'row',ratio:.3,first:{id:'parameters-group',type:'tabs',tabs:['parameters'],active:'parameters'},second:{id:'pair',type:'split',axis:'row',ratio:.5,first:{id:'objects-group',type:'tabs',tabs:['objects'],active:'objects'},second:{id:'script-group',type:'tabs',tabs:['object'],active:'object'}}};
 const next=moveWorkspacePanel(w,'object',null,'pair','bottom');
 expect(next.root?.type).toBe('split');if(next.root?.type!=='split')throw new Error('root');
 expect(next.root.first.id).toBe('parameters-group');expect(next.root.second.type).toBe('split');
 if(next.root.second.type!=='split')throw new Error('pair');expect(next.root.second.axis).toBe('column');
 expect(dockLeaves(next.root.second.first)[0].tabs).toEqual(['objects']);expect(dockLeaves(next.root.second.second)[0].tabs).toEqual(['object']);
 const center=moveWorkspacePanel(w,'object',null,'pair','center');expect(dockLeaves(center.root).find(l=>l.tabs.includes('objects'))?.tabs).toEqual(['objects','object']);
});
test('tab insertion reorders in either direction and supports incoming tabs without changing siblings',()=>{
 let w=defaultWorkspace();w=moveWorkspacePanel(w,'globals',null,'details','center','states');
 expect(dockLeaves(w.root).find(l=>l.id==='details')?.tabs.slice(0,4)).toEqual(['behaviour','globals','states','parameters']);
 w=moveWorkspacePanel(w,'behaviour',null,'details','center','object');
 expect(dockLeaves(w.root).find(l=>l.id==='details')?.tabs.slice(-4)).toEqual(['modules','behaviour','object','assistant']);
 const unchanged=moveWorkspacePanel(w,'states',null,'details','center','states');expect(unchanged).toBe(w);
 w=moveWorkspacePanel(w,'scene',null,'details','center','globals');expect(dockLeaves(w.root).find(l=>l.id==='details')?.tabs[0]).toBe('scene');
});
