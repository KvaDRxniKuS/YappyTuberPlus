import {test,expect} from '@playwright/test';
import {defaultWorkspace,moveWorkspacePanel,dockLeaves} from '../../src/engine/workspace';
import {panelIsOpen,hideWorkspacePanels,restoreWorkspacePanels} from '../../src/engine/workspaceVisibility';
import {createWorkspaceProfile,deleteWorkspaceProfile,renameWorkspaceProfile,trackWorkspaceProfile,type WorkspaceProfiles} from '../../src/engine/workspaceProfiles';
test('panel batch hides every host and restores exactly its last members without affecting later copies',()=>{
 let w=moveWorkspacePanel(defaultWorkspace(),'object','host',null,'center');w.panels.push({id:'pinned',kind:'object',binding:'character'});w.root={id:'new',type:'split',axis:'column',ratio:.5,first:w.root!,second:{id:'pinned-group',type:'tabs',tabs:['pinned'],active:'pinned'}};
 const saved=structuredClone(w),ids=new Set(['object','pinned']);let hidden=hideWorkspacePanels(w,ids);expect(hidden.panels.filter(p=>ids.has(p.id)).every(p=>!panelIsOpen(hidden,p))).toBe(true);
 hidden.panels.push({id:'other',kind:'object',binding:'auto'});const restored=restoreWorkspacePanels(hidden,saved,ids);expect(restored.panels.find(p=>p.id==='object')?.window).toBe('open');expect(dockLeaves(restored.root).some(l=>l.tabs.includes('pinned'))).toBe(true);expect(panelIsOpen(restored,restored.panels.find(p=>p.id==='other')!)).toBe(false);expect(restored.root).toEqual(saved.root);
});
test('standard is immutable, plus creates distinct named copies, rename is explicit and user edits autosave',()=>{
 let book:WorkspaceProfiles={selected:'standard',items:[]};const w=defaultWorkspace();expect(deleteWorkspaceProfile(book,'standard')).toBe(book);expect(renameWorkspaceProfile(book,'standard','other')).toBe(book);
 const changed=moveWorkspacePanel(w,'scene',null,'details','center');book=trackWorkspaceProfile(book,changed);expect(book.selected).toBe('modified');book=createWorkspaceProfile(book,changed);const first=book.selected;book=createWorkspaceProfile(book,w);expect(book.items.map(p=>p.name)).toEqual(['Новая раскладка','Новая раскладка 1']);book=renameWorkspaceProfile(book,book.selected,'Рабочая');expect(book.items[1].name).toBe('Рабочая');book=trackWorkspaceProfile(book,changed);expect(book.items[1].workspace).toEqual(changed);book=deleteWorkspaceProfile(book,first);expect(book.items).toHaveLength(1);
});
