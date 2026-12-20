type FrameState<T>={inFlight:number;sentAt:number;pending:{frame:T;force:boolean}|null;lastSent:T|null};
/** Per-host backpressure for disposable visual frames. Editing RPC never uses this.
 * Frames are immutable: identical object references need not be cloned twice.
 * Explicit force bootstraps newly mounted frame refs, even while one is in flight.
 */
export class LatestFrameStream<T>{
 private hosts=new Map<string,FrameState<T>>();
 private sequence=0;
 constructor(private send:(host:string,frame:T,sequence:number)=>void,private now=()=>performance.now(),private timeoutMs=3000){}
 offer(host:string,frame:T,force=false){
  let state=this.hosts.get(host);
  if(!state){state={inFlight:0,sentAt:0,pending:null,lastSent:null};this.hosts.set(host,state);}
  const expired=!!state.inFlight&&this.now()-state.sentAt>=this.timeoutMs;
  if(!force&&!expired&&state.lastSent===frame){if(!state.pending?.force||state.pending.frame!==frame)state.pending=null;return;}
  state.pending={frame,force:force||!!(state.pending?.force&&state.pending.frame===frame)};
  if(!state.inFlight||expired)this.deliver(host,state);
 }
 acknowledge(host:string,sequence:number){const state=this.hosts.get(host);if(!state||state.inFlight!==sequence)return;state.inFlight=0;if(state.pending!==null)this.deliver(host,state);}
 /** Called by the owner's existing maintenance timer. A lost ACK must not
  * strand the final pending frame when animation stops producing new offers.
  * Do not retry without a pending frame or create a timer per window. */
 flushExpired(){
  const now=this.now();
  for(const [host,state] of this.hosts)if(state.pending!==null&&state.inFlight&&now-state.sentAt>=this.timeoutMs)this.deliver(host,state);
 }
 reset(host:string){this.hosts.delete(host);}
 retain(hosts:Set<string>){for(const host of this.hosts.keys())if(!hosts.has(host))this.hosts.delete(host);}
 clear(){this.hosts.clear();}
 get size(){return this.hosts.size;}
 private deliver(host:string,state:FrameState<T>){if(state.pending===null)return;const {frame}=state.pending;state.pending=null;state.lastSent=frame;state.inFlight=++this.sequence;state.sentAt=this.now();this.send(host,frame,state.inFlight);}
}

/** New children echo the sender transport. Older children omit the field;
 * keep compatibility, but only the echoed form protects transport restarts. */
export function frameAckMatchesEndpoint(ack:unknown,current:string|undefined):boolean{
 return ack===undefined||(typeof ack==='string'&&current!==undefined&&ack===current);
}
