/** Preview arbitration never falls back to an older view when its owner leaves. */
export class PreviewOwnership<T>{
 owner:string|null=null;private values=new Map<string,T>();
 get current():T|null{return this.owner===null?null:this.values.get(this.owner)??null;}
 claim(source:string){this.owner=source;return this.current;}
 update(source:string,value:T|null){
  if(value===null){this.values.delete(source);if(this.owner===source)this.owner=null;}
  else {this.values.set(source,value);if(this.owner===null)this.owner=source;}
  return this.current;
 }
 clear(){this.values.clear();this.owner=null;}
}
