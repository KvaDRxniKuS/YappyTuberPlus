import {test,expect} from '@playwright/test';
import {activateDockTab,filterDock,type DockTabs} from '../../src/engine/workspace';
test('removing active tab restores previous surviving active tab, then nearest neighbor',()=>{
 let node:DockTabs={id:'tabs',type:'tabs',tabs:['a','b','c','d'],active:'a'};
 node=activateDockTab(node,'c');node=activateDockTab(node,'d');node=activateDockTab(node,'b');
 expect((filterDock(node,id=>id!=='b') as DockTabs).active).toBe('d');
 expect((filterDock(node,id=>!['b','d'].includes(id)) as DockTabs).active).toBe('c');
 expect((filterDock({...node,history:[]},id=>id!=='b') as DockTabs).active).toBe('a');
});
