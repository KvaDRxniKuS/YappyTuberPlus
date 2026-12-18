import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {normalizePreset} from '../../src/engine/preset';
import {neutralFrame} from '../../src/engine/frame';
import {prepareRigMeshes} from '../../src/render/rigCanvas';
import {readStates} from '../../src/engine/states';

for(const count of [100,200])test(`stress project with ${count} meshes survives loading and really deforms`,()=>{
 const raw=JSON.parse(readFileSync(`benchmarks/mesh-stress-${count}x100.yappy.json`,'utf8'));const preset=normalizePreset(raw);expect(preset.objects).toHaveLength(count);expect(new Set(preset.objects.map(o=>o.image)).size).toBe(count);
 for(const object of preset.objects){expect(object.artMesh?.vertices).toHaveLength(100);expect(object.artMesh?.triangles).toHaveLength(162);expect(Object.keys(readStates(object.script).layers[0].poses[1].points??{})).toHaveLength(100);expect(object.script).toContain('stress_motion = 0.5 + 0.5 * sin(time * 3)');}
 const frame=neutralFrame(preset),frame2=neutralFrame(preset);for(const obj of preset.objects){(frame.vars??={})[obj.id]={states_art_w0_0:1,states_art_w0_1:0};(frame2.vars??={})[obj.id]={states_art_w0_0:0,states_art_w0_1:1};}
 const one=prepareRigMeshes(preset,frame),two=prepareRigMeshes(preset,frame2);expect(Object.keys(one)).toHaveLength(count);
 for(const object of preset.objects)expect(two[object.id].targets.some((p,i)=>p.x!==one[object.id].targets[i].x||p.y!==one[object.id].targets[i].y)).toBe(true);
});

test('fixture generator supports more than 1024 objects', async()=>{
 const {meshStressFixture}=await import('../../src/engine/meshStressFixture');
 const project=meshStressFixture(Array(1100).fill('data:image/png;base64,AA=='));
 expect(project.objects).toHaveLength(1100);
 expect(project.objects[1099].id).toBe('detail_1099');
});
