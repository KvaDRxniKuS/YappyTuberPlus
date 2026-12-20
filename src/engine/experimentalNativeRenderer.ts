/** Experimental lifecycle adapter; not connected to the application renderer.
 * The caller owns and renders the authoritative WebGL scene and may only opt in
 * after parity, surface presentation and project lifecycle integration pass.
 * A device's `lost` promise resolves on loss; rejection also counts as loss.
 */
export interface ExperimentalNativeDevice<Frame> {
 render(frame:Frame):void;
 dispose():void;
 readonly lost:Promise<unknown>;
}

export class ExperimentalNativeRenderer<Frame> {
 private generation=0;
 private active:ExperimentalNativeDevice<Frame>|null=null;
 private pending=false;
 private closed=false;
 constructor(private readonly fallback:(frame:Frame)=>void) {}
 get mode():'fallback'|'starting'|'native'|'closed' {
  return this.closed?'closed':this.active?'native':this.pending?'starting':'fallback';
 }
 /** Preparation never suppresses fallback. A newer start/stop invalidates
  * pending factories; their eventual devices are disposed, not installed. */
 async start(factory:()=>Promise<ExperimentalNativeDevice<Frame>>):Promise<boolean> {
  if(this.closed)return false;
  const token=++this.generation;this.pending=true;this.release();
  let device:ExperimentalNativeDevice<Frame>;
  try { device=await factory(); }
  catch { if(token===this.generation)this.pending=false;return false; }
  // Subscribe even for a stale factory result: disposing it may itself reject
  // the loss promise and must not create an unhandled rejection.
  // A loss delivered after replacement cannot
  // retire a newer device. Never let callback/cleanup exceptions escape.
  const onLoss=()=>{if(token===this.generation&&this.active===device){this.generation++;this.pending=false;this.release();}};
  try { device.lost.then(onLoss,onLoss); }
  catch { this.dispose(device);if(token===this.generation)this.pending=false;return false; }
  if(this.closed||token!==this.generation){this.dispose(device);return false;}
  this.active=device;this.pending=false;return true;
 }
 /** Failed synchronous submission falls back on the same frame. A real GPU
  * adapter must also report asynchronous validation/presentation failure via
  * `lost`; this helper cannot detect errors the adapter fails to report. */
 render(frame:Frame):void {
  if(this.closed)throw new Error('Renderer closed');
  const device=this.active;
  if(device){try {device.render(frame);return;} catch {this.generation++;this.release();}}
  this.fallback(frame);
 }
 stop():void {if(this.closed)return;this.generation++;this.pending=false;this.release();}
 close():void {if(this.closed)return;this.stop();this.closed=true;}
 private release():void {const device=this.active;this.active=null;if(device)this.dispose(device);}
 private dispose(device:ExperimentalNativeDevice<Frame>):void {try {device.dispose();}catch {/* fallback must survive teardown failure */}}
}
