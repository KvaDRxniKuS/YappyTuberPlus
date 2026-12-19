/** Experimental YMF1 frame decoder. Not used by the running application.
 * The caller must obtain the trusted ordered static manifest for this exact
 * revision first. The returned arrays own their data and can outlive the input. */
export function decodeNativeMeshFrame(bytes:Uint8Array,session:Uint8Array,revision:bigint,vertexCounts:readonly number[]):{sequence:bigint;meshes:Float64Array[]}{
 const data=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
 if(data.byteLength<40||data.getUint8(0)!==0x59||data.getUint8(1)!==0x4d||data.getUint8(2)!==0x46||data.getUint8(3)!==0x31)throw new Error('Invalid mesh frame header');
 if(session.length!==16||session.some((value,i)=>data.getUint8(4+i)!==value))throw new Error('Stale mesh frame session');
 if(data.getBigUint64(20,true)!==revision)throw new Error('Stale mesh frame revision');
 const sequence=data.getBigUint64(28,true);if(sequence===0n)throw new Error('Invalid mesh frame sequence');
 if(data.getUint32(36,true)!==vertexCounts.length)throw new Error('Mesh frame manifest mismatch');
 let offset=40;const slices:Array<{start:number;count:number}>=[];
 // Validate the entire frame before allocating output: truncated or malicious
 // counts cannot cause a partial update or unbounded allocation.
 for(const expected of vertexCounts){
  if(!Number.isSafeInteger(expected)||expected<0||expected>0xffffffff||offset+4>data.byteLength)throw new Error('Invalid mesh frame count');
  const count=data.getUint32(offset,true);offset+=4;
  if(count!==expected||count>Math.floor((data.byteLength-offset)/16))throw new Error('Mesh frame vertex mismatch');
  slices.push({start:offset,count});offset+=count*16;
 }
 if(offset!==data.byteLength)throw new Error('Trailing mesh frame data');
 const result:Float64Array[]=[];
 for(const slice of slices){
  const values=new Float64Array(slice.count*2);
  for(let i=0;i<values.length;i++){const value=data.getFloat64(slice.start+i*8,true);if(!Number.isFinite(value))throw new Error('Non-finite mesh frame vertex');values[i]=value;}
  result.push(values);
 }
 return {sequence,meshes:result};
}

/** Visual frames only: actions and editing commands require a reliable channel.
 * A receiver is tied to one session+revision; stale or malformed frames never
 * advance its sequence or replace its last valid data. */
export class NativeMeshFrameReceiver {
 private sequence=0n;
 private readonly session:Uint8Array;
 private readonly counts:number[];
 constructor(session:Uint8Array,private readonly revision:bigint,counts:readonly number[]){
  if(session.length!==16)throw new Error('Invalid mesh frame session');
  this.session=session.slice();this.counts=[...counts];
 }
 accept(bytes:Uint8Array):Float64Array[]|null {
  const frame=decodeNativeMeshFrame(bytes,this.session,this.revision,this.counts);
  if(frame.sequence<=this.sequence)return null;
  this.sequence=frame.sequence;return frame.meshes;
 }
}
