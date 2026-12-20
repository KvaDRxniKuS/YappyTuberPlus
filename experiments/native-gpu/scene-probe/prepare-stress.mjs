// Decode only the repository's synthetic stress fixture: 8-bit, RGBA,
// non-interlaced, unfiltered PNG rows. Not a general project/image importer.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {inflateSync} from 'node:zlib';
import {dirname} from 'node:path';
const [input='benchmarks/mesh-stress-100x100.yappy.json',output='.cache/native-gpu-probe/stress-textures.bin']=process.argv.slice(2);
const project=JSON.parse(await readFile(input,'utf8'));
if(!Array.isArray(project.objects))throw Error('missing objects');
const u32=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n);return b;};
const chunks=[Buffer.from('YTX2'),u32(project.objects.length)];
for(const object of project.objects){
 if(typeof object.id!=='string'||!object.id||typeof object.image!=='string'||!object.image.startsWith('data:image/png;base64,'))throw Error('expected id and inline PNG');
 const bytes=Buffer.from(object.image.slice(22),'base64');
 if(!bytes.subarray(0,8).equals(Buffer.from([137,80,78,71,13,10,26,10])))throw Error('invalid PNG signature');
 let p=8,width=0,height=0,ended=false,parts=[];
 while(p+12<=bytes.length){
  const n=bytes.readUInt32BE(p),end=p+12+n;if(end>bytes.length)throw Error('truncated PNG');
  const tag=bytes.toString('ascii',p+4,p+8),data=bytes.subarray(p+8,p+8+n);
  if(tag==='IHDR'){
   if(n!==13||width||data[8]!==8||data[9]!==6||data[10]||data[11]||data[12])throw Error('unsupported PNG');
   width=data.readUInt32BE(0);height=data.readUInt32BE(4);if(!width||!height||width>2048||height>2048)throw Error('invalid fixture dimensions');
  }else if(tag==='IDAT')parts.push(data);else if(tag==='IEND'){ended=true;break;}
  p=end;
 }
 if(!width||!height||!ended||!parts.length)throw Error('incomplete PNG');
 const raw=inflateSync(Buffer.concat(parts),{maxOutputLength:(width*4+1)*height});
 if(raw.length!==(width*4+1)*height)throw Error('unexpected PNG data size');
 const rgba=Buffer.alloc(width*height*4);
 for(let y=0;y<height;y++){
  const row=y*(width*4+1);if(raw[row]!==0)throw Error('unsupported PNG row filter');
  for(let x=0;x<width;x++){
   const src=row+1+x*4,dst=(y*width+x)*4,a=raw[src+3];
   for(let c=0;c<3;c++)rgba[dst+c]=Math.round(raw[src+c]*a/255);rgba[dst+3]=a;
  }
 }
 const id=Buffer.from(object.id,'utf8'),source=Buffer.from(object.image,'utf8');
 chunks.push(u32(id.length),id,u32(source.length),source,u32(width),u32(height),rgba);
}
await mkdir(dirname(output),{recursive:true});await writeFile(output,Buffer.concat(chunks));
console.log(`Prepared ${project.objects.length} fixture textures in ${output}`);
