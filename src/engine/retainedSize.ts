/** Conservative JS data estimate, not V8/WebView process memory.
 * Count shared subtrees once; never stringify large project snapshots. */
export function retainedDataBytes(roots:readonly unknown[],stopAfter=Infinity):number {
 const objects=new Set<object>(),strings=new Set<string>();
 const stack=[...roots];let bytes=0;
 while(stack.length&&bytes<=stopAfter){
  const value=stack.pop();
  if(typeof value==='string'){
   if(!strings.has(value)){strings.add(value);bytes+=24+value.length*2;}
  }else if(typeof value==='number'||typeof value==='boolean')bytes+=8;
  else if(value&&typeof value==='object'&&!objects.has(value)){
   objects.add(value);bytes+=32;
   if(ArrayBuffer.isView(value))bytes+=value.byteLength;
   else if(value instanceof ArrayBuffer)bytes+=value.byteLength;
   else for(const [key,item] of Object.entries(value)){bytes+=16+key.length*2;stack.push(item);}
  }
 }
 return bytes;
}
