// Reproducible synthetic transforms on the checked-in stress fixture; leaves
// sources untouched and retains the exact same texture IDs/image strings.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {dirname} from 'node:path';
const [input='benchmarks/mesh-stress-100x100.yappy.json',output='.cache/native-gpu-probe/stress-transforms.json']=process.argv.slice(2);
const project=JSON.parse(await readFile(input,'utf8'));
if(!Array.isArray(project.objects))throw Error('missing objects');
project.objects.forEach((object,i)=>{
 if(!object.base||object.kind!=='sprite')throw Error('expected fixture sprites');
 Object.assign(object.base,{rotation:(i%5-2)*3,sizeX:.8+(i%3)*.1,sizeY:.9+(i%2)*.1,skewX:(i%3-1)*3,skewY:(i%5-2)*2});
});
await mkdir(dirname(output),{recursive:true});await writeFile(output,JSON.stringify(project));
console.log(`Prepared ${project.objects.length} transformed fixture objects in ${output}`);
