// Reduce only the face set, retaining all vertices so the browser's transformed
// mesh bounds and offscreen viewport do not change. This is a diagnostic fixture,
// not a topology simplification for real scenes.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {dirname} from 'node:path';
const [input='.cache/native-gpu-probe/stress-one.json',output='.cache/native-gpu-probe/stress-one-triangle.json']=process.argv.slice(2);
const project=JSON.parse(await readFile(input,'utf8'));
if(!Array.isArray(project.objects)||project.objects.length!==1||project.objects[0].id!=='detail_18')throw Error('expected isolated detail_18 fixture');
const mesh=project.objects[0].artMesh;
if(!Array.isArray(mesh?.vertices)||mesh.vertices.length!==100||!Array.isArray(mesh.triangles)||mesh.triangles.length!==162||JSON.stringify(mesh.triangles[33])!==JSON.stringify(['v17','v28','v27']))throw Error('expected original stress mesh topology');
mesh.triangles=[mesh.triangles[33]];
await mkdir(dirname(output),{recursive:true});await writeFile(output,JSON.stringify(project));
console.log(`Prepared one-face diagnostic fixture in ${output}`);
