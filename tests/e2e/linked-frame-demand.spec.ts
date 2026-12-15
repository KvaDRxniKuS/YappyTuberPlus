import {test,expect} from '@playwright/test';
import {linkedHostNeedsFrames} from '../../src/workspace/linkedFrameDemand';
import {defaultWorkspace,moveWorkspacePanel} from '../../src/engine/workspace';
test('an objects-only host skips live frames; scene, split panels and unknown layouts remain subscribed',()=>{
 let w=moveWorkspacePanel(defaultWorkspace(),'objects','host',null,'center');expect(linkedHostNeedsFrames(w,'host')).toBe(false);
 w=moveWorkspacePanel(w,'scene','host',null,'right');expect(linkedHostNeedsFrames(w,'host')).toBe(true);
 expect(linkedHostNeedsFrames(defaultWorkspace(),'missing')).toBe(true);
});
