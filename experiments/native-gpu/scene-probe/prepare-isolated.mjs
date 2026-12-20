// Reduce a generated stress fixture to one object without changing geometry,
// coordinates or image. Run prepare-stress.mjs on the result for its textures.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {dirname} from 'node:path';
const [input='.cache/native-gpu-probe/stress-overlap.json',output='.cache/native-gpu-probe/stress-one.json',id='detail_18']=process.argv.slice(2);
const project=JSON.parse(await readFile(input,'utf8'));
if(!Array.isArray(project.objects))throw Error('missing objects');
const found=project.objects.filter(object=>object.id===id);
if(found.length!==1)throw Error('expected exactly one matching fixture object');
project.objects=found;
await mkdir(dirname(output),{recursive:true});await writeFile(output,JSON.stringify(project));
console.log(`Prepared isolated fixture object ${id} in ${output}`);
