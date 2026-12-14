/** One write at a time, shared by manual save, autosave and exit. */
export class ExclusiveTask<T>{
 private pending:Promise<T>|null=null;
 run(task:()=>Promise<T>):Promise<T>{if(this.pending)return this.pending;const current=Promise.resolve().then(task);this.pending=current;void current.then(()=>{if(this.pending===current)this.pending=null;},()=>{if(this.pending===current)this.pending=null;});return current;}
}
export async function saveEditorSnapshot<T,R>(flush:()=>Promise<void>,read:()=>T,write:(snapshot:T)=>Promise<R>){await flush();const snapshot=read();return {snapshot,result:await write(snapshot)};}
export interface EditorCloseDependencies {flush:()=>Promise<void>;dirty:()=>boolean;warn:()=>boolean;save:()=>Promise<boolean>;persistRecovery:()=>void;closeOutputs:()=>Promise<void>;prompt:(open:boolean)=>void;error:(error:unknown)=>void}
export class EditorCloseFlow{
 private finish:(()=>void)|null=null;private busy=false;
 constructor(private dependencies:()=>EditorCloseDependencies){}
 get pending(){return this.finish!==null;}
 async request(finish:()=>void){if(this.pending||this.busy)return;this.finish=finish;this.busy=true;try{await this.dependencies().flush();if(this.dependencies().warn()&&this.dependencies().dirty()){this.dependencies().prompt(true);return;}await this.complete();}catch(e){this.finish=null;this.dependencies().error(e);}finally{this.busy=false;}}
 cancel(){if(this.busy)return;this.finish=null;this.dependencies().prompt(false);}
 async accept(save:boolean){if(this.busy||!this.finish)return;this.busy=true;try{if(save){if(!await this.dependencies().save())return;if(this.dependencies().dirty()){this.dependencies().error(new Error('Во время сохранения появились новые изменения. Сохраните их перед выходом.'));return;}}await this.complete(save);}catch(e){this.dependencies().error(e);}finally{this.busy=false;}}
 private async complete(requireClean=false){await this.dependencies().flush();if(requireClean&&this.dependencies().dirty()){this.dependencies().error(new Error('После синхронизации появились новые изменения. Сохраните их перед выходом.'));return;}this.dependencies().persistRecovery();await this.dependencies().closeOutputs();const finish=this.finish;this.finish=null;this.dependencies().prompt(false);finish?.();}
}
