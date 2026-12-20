/** Ordering for disposable frames received by one linked window. Sender
 * endpoints identify an owner transport lifetime; frame sequences restart when
 * a new transport is created. Retired endpoints cannot roll the view back.
 * This does not make the transport reliable or order non-frame messages. */
export class LinkedFrameOrder {
 private current:string|null=null;
 private retired=new Set<string>();
 private last=0;
 accept(endpoint:unknown,sequence:unknown):boolean{
  // Older senders without a sequence keep their existing compatibility path.
  if(sequence===undefined)return true;
  if(typeof endpoint!=='string'||!endpoint||typeof sequence!=='number'||!Number.isSafeInteger(sequence)||sequence<=0)return false;
  if(endpoint!==this.current){
   if(this.retired.has(endpoint))return false;
   if(this.current!==null){
    this.retired.add(this.current);
    // Bounded transport-lifetime history; no frame or project data retained.
    if(this.retired.size>64)this.retired.delete(this.retired.values().next().value!);
   }
   this.current=endpoint;this.last=0;
  }
  if(sequence<=this.last)return false;
  this.last=sequence;return true;
 }
}
