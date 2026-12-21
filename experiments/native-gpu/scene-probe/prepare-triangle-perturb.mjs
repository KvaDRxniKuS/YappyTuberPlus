// Move v27 slightly in local X to test the suspected subpixel boundary. The
// original texture, UVs, other vertices and triangle remain unchanged. This
// deliberately changes the fixture and is not a production workaround.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {dirname} from 'node:path';
const [direction,input='.cache/native-gpu-probe/stress-one-triangle.json',output=`.cache/native-gpu-probe/triangle-${direction}.json`]=process.argv.slice(2);
if(direction!=='plus'&&direction!=='minus')throw Error('pass plus or minus');
const project=JSON.parse(await readFile(input,'utf8')),objects=project.objects;
if(!Array.isArray(objects)||objects.length!==1||objects[0].id!=='detail_18')throw Error('expected isolated detail_18 fixture');
const mesh=objects[0].artMesh,vertex=mesh?.vertices?.[27];
if(mesh.vertices.length!==100||JSON.stringify(mesh.triangles)!==JSON.stringify([['v17','v28','v27']])||vertex?.id!=='v27'||Math.abs(vertex.rest.x-62.22222222222222)>1e-12)throw Error('expected unmodified one-face fixture');
vertex.rest.x+=direction==='plus'?.01:-.01;
await mkdir(dirname(output),{recursive:true});await writeFile(output,JSON.stringify(project));
console.log(`Prepared ${direction} perturbation in ${output}`);
