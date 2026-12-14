/** Serial file operations; only adjacent requests for the same operation coalesce.
 * Save As must never be replaced by an in-flight autosave's result.
 */
export class ExclusiveTask<T> {
 private tail:{key:string;promise:Promise<T>}|null=null;
 get busy(){return this.tail!==null;}
 run(task:()=>Promise<T>,key='default'):Promise<T>{
  if(this.tail?.key===key)return this.tail.promise;
  const before=this.tail?.promise;
  const promise=(before?before.then(()=>{},()=>{}):Promise.resolve()).then(task);
  const entry={key,promise};this.tail=entry;
  const clear=()=>{if(this.tail===entry)this.tail=null;};
  void promise.then(clear,clear);
  return promise;
 }
 /** Includes operations queued while waiting, even when a write fails. */
 async idle():Promise<void>{while(this.tail){try{await this.tail.promise;}catch{/* callers report write errors */}}}
}
export async function saveEditorSnapshot<T,R>(flush:()=>Promise<void>,read:()=>T,write:(snapshot:T)=>Promise<R>){
 await flush();const snapshot=read();return {snapshot,result:await write(snapshot)};
}
export interface EditorCloseDependencies {
 flush:()=>Promise<void>;dirty:()=>boolean;warn:()=>boolean;save:()=>Promise<boolean>;
 persistRecovery:()=>void;closeOutputs:()=>Promise<void>;prompt:(open:boolean)=>void;error:(error:unknown)=>void;
}
export class EditorCloseFlow {
 private finish:(()=>void)|null=null;
 private busy=false;
 constructor(private dependencies:()=>EditorCloseDependencies){}
 get pending(){return this.finish!==null;}
 async request(finish:()=>void){
  if(this.pending||this.busy)return;
  this.finish=finish;this.busy=true;
  try{
   await this.dependencies().flush();
   if(this.dependencies().warn()&&this.dependencies().dirty()){this.dependencies().prompt(true);return;}
   await this.complete('automatic');
  }catch(e){this.finish=null;this.dependencies().error(e);}
  finally{this.busy=false;}
 }
 cancel(){if(this.busy)return;this.finish=null;this.dependencies().prompt(false);}
 async accept(save:boolean){
  if(this.busy||!this.finish)return;
  this.busy=true;
  try{
   if(save){
    if(!await this.dependencies().save())return;
    if(this.dependencies().dirty()){
     this.dependencies().error(new Error('Во время сохранения появились новые изменения. Сохраните их перед выходом.'));return;
    }
   }
   await this.complete(save?'saved':'discard');
  }catch(e){this.dependencies().error(e);}
  finally{this.busy=false;}
 }
 private async complete(decision:'automatic'|'saved'|'discard'){
  await this.dependencies().flush();
  if(this.dependencies().dirty()){
   if(decision==='saved'){
    this.dependencies().error(new Error('После синхронизации появились новые изменения. Сохраните их перед выходом.'));return;
   }
   // A clean project can become dirty during the final child-window flush.
   if(decision==='automatic'&&this.dependencies().warn()){this.dependencies().prompt(true);return;}
  }
  this.dependencies().persistRecovery();
  await this.dependencies().closeOutputs();
  const finish=this.finish;this.finish=null;this.dependencies().prompt(false);finish?.();
 }
}
