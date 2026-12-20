// Control for the regular 10x10 fixture: same image/corner coordinates but
// only the two outer triangles. This is not valid for general deformed meshes.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {dirname} from 'node:path';
const [input='.cache/native-gpu-probe/stress-one.json',output='.cache/native-gpu-probe/stress-one-quad.json']=process.argv.slice(2);
const project=JSON.parse(await readFile(input,'utf8'));
if(!Array.isArray(project.objects)||project.objects.length!==1)throw Error('expected isolated fixture');
const mesh=project.objects[0].artMesh,vertices=mesh?.vertices;
if(!Array.isArray(vertices)||vertices.length!==100||[0,9,99,90].some(i=>vertices[i].id!==`v${i}`))throw Error('expected regular stress mesh');
mesh.vertices=[vertices[0],vertices[9],vertices[99],vertices[90]];mesh.triangles=[['v0','v9','v99'],['v0','v99','v90']];
await mkdir(dirname(output),{recursive:true});await writeFile(output,JSON.stringify(project));
console.log(`Prepared two-triangle fixture in ${output}`);
