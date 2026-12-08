/** Bounded output history for the scope; time and values come only from the engine. */
export class SignalHistory {
 private samples:{time:number;value:number}[]=[];
 push(time:number,value:number){
  if(!Number.isFinite(time)||!Number.isFinite(value))return [];
  const last=this.samples.at(-1);
  if(last&&time<last.time)this.samples=[];
  if(this.samples.at(-1)?.time===time)this.samples[this.samples.length-1]={time,value};
  else this.samples.push({time,value});
  this.samples=this.samples.filter(p=>p.time>=time-4).slice(-2048);
  let min=Infinity,max=-Infinity;
  for(const p of this.samples){min=Math.min(min,p.value);max=Math.max(max,p.value);}
  const center=(min+max)/2,half=Math.max((max-min)/2,Math.abs(center)*.05,.01);
  return this.samples.map(p=>({x:399-(time-p.time)/4*398,y:60-(p.value-center)/half*49}));
 }
}
