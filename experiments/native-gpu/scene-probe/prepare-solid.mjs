// Replace only the image in the isolated fixture with a solid RGBA PNG.
// Used to separate geometry/coverage from image sampling in pixel experiments.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {dirname} from 'node:path';
const [input='.cache/native-gpu-probe/stress-one.json',output='.cache/native-gpu-probe/stress-one-white.json']=process.argv.slice(2);
const project=JSON.parse(await readFile(input,'utf8'));
if(!Array.isArray(project.objects)||project.objects.length!==1)throw Error('expected isolated fixture');
project.objects[0].image='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAAkklEQVR4nO3QQREAAAiAMPuX1hh7yBJwzD43OkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAK0BOkBrgA7QGqADtAboAO0ARtDDsqXe37wAAAAASUVORK5CYII=';
await mkdir(dirname(output),{recursive:true});await writeFile(output,JSON.stringify(project));
console.log(`Prepared solid-image fixture in ${output}`);
