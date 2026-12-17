/** Create a separate portable project; never touches the user's current project. */
import {writeFile,mkdir} from 'node:fs/promises';
import {deflateSync} from 'node:zlib';
import {createServer} from 'vite';
const requested=process.argv[2]===undefined?100:Number(process.argv[2]);
if(!Number.isInteger(requested)||requested<1||requested>256)throw new Error('Object count must be an integer from 1 to 256');
const crc=(bytes)=>{let c=0xffffffff;for(const b of bytes){c^=b;for(let i=0;i<8;i++)c=(c>>>1)^((c&1)?0xedb88320:0);}return (c^0xffffffff)>>>0;};
const chunk=(type,data)=>{const name=Buffer.from(type),length=Buffer.alloc(4),sum=Buffer.alloc(4);length.writeUInt32BE(data.length);sum.writeUInt32BE(crc(Buffer.concat([name,data])));return Buffer.concat([length,name,data,sum]);};
function texture(index){
 const width=64,height=64,raw=Buffer.alloc((width*4+1)*height),r=60+(index*31)%170,g=60+(index*67)%170,b=60+(index*97)%170;
 for(let y=0;y<height;y++)for(let x=0;x<width;x++){const p=y*(width*4+1)+1+x*4,inside=((x-31.5)**2+(y-31.5)**2)<(29**2),light=((Math.floor(x/8)+Math.floor(y/8))%2)*35;raw[p]=Math.min(255,r+light);raw[p+1]=Math.min(255,g+light);raw[p+2]=Math.min(255,b+light);raw[p+3]=inside?255:0;}
 const header=Buffer.alloc(13);header.writeUInt32BE(width);header.writeUInt32BE(height,4);header[8]=8;header[9]=6;
 return 'data:image/png;base64,'+Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',header),...(index>=100?[chunk('tEXt',Buffer.from(`stress-id\0${index}`))]:[]),chunk('IDAT',deflateSync(raw)),chunk('IEND',Buffer.alloc(0))]).toString('base64');
}
const server=await createServer({configFile:false,optimizeDeps:{noDiscovery:true,include:[]},server:{middlewareMode:true,watch:null},appType:'custom',logLevel:'error'});
try{const {meshStressFixture}=await server.ssrLoadModule('/src/engine/meshStressFixture.ts');const images=Array.from({length:requested},(_,i)=>texture(i));const fixture=meshStressFixture(images);await mkdir('benchmarks',{recursive:true});const path=`benchmarks/mesh-stress-${requested}x100.yappy.json`;await writeFile(path,JSON.stringify(fixture));console.log(`Created ${path}: ${requested} objects, 100 vertices and 162 triangles each, ${requested} synthetic textures.`);}finally{await server.close();}
