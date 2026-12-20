// Add overlapping semi-transparent sprites to the generated transform fixture.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {dirname} from 'node:path';
const [input='.cache/native-gpu-probe/stress-transforms.json',output='.cache/native-gpu-probe/stress-opacity.json']=process.argv.slice(2);
const project=JSON.parse(await readFile(input,'utf8'));
if(!Array.isArray(project.objects))throw Error('missing objects');
project.objects.forEach((object,i)=>{
 if(!object.base||object.kind!=='sprite')throw Error('expected fixture sprites');
 object.base.opacity=process.env.NATIVE_GPU_OPAQUE==='1'?1:[.25,.5,.75,1][i%4];object.base.sizeX*=1.35;object.base.sizeY*=1.35;
});
await mkdir(dirname(output),{recursive:true});await writeFile(output,JSON.stringify(project));
console.log(`Prepared ${project.objects.length} overlapping fixture objects in ${output}`);
