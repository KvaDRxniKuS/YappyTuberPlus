/** Per-host backpressure for disposable visual frames. Editing RPC never uses this.
 * A slow WebView gets one frame in flight and only the latest pending frame.
 */
export class LatestFrameStream<T>{
 private hosts=new Map<string,{inFlight:number;sentAt:number;pending:T|null}>();
 private sequence=0;
 constructor(private send:(host:string,frame:T,sequence:number)=>void,private now=()=>performance.now(),private timeoutMs=3000){}
 offer(host:string,frame:T){
  let state=this.hosts.get(host);
  if(!state){state={inFlight:0,sentAt:0,pending:null};this.hosts.set(host,state);}
  state.pending=frame;
  if(!state.inFlight||this.now()-state.sentAt>=this.timeoutMs)this.deliver(host,state);
 }
 acknowledge(host:string,sequence:number){
  const state=this.hosts.get(host);if(!state||state.inFlight!==sequence)return;
  state.inFlight=0;if(state.pending!==null)this.deliver(host,state);
 }
 reset(host:string){this.hosts.delete(host);}
 retain(hosts:Set<string>){for(const host of this.hosts.keys())if(!hosts.has(host))this.hosts.delete(host);}
 clear(){this.hosts.clear();}
 get size(){return this.hosts.size;}
 private deliver(host:string,state:{inFlight:number;sentAt:number;pending:T|null}){
  if(state.pending===null)return;const frame=state.pending;state.pending=null;
  state.inFlight=++this.sequence;state.sentAt=this.now();this.send(host,frame,state.inFlight);
 }
}
