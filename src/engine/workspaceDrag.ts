import type {WindowBounds} from './panelLink';
export interface DesktopPoint {x:number;y:number}
export interface SharedDockDrag {source:string|null;panel?:string;node?:string}
export const containsDesktopPoint=(rect:WindowBounds,point:DesktopPoint)=>point.x>=rect.x&&point.y>=rect.y&&point.x<rect.x+rect.width&&point.y<rect.y+rect.height;
/** DOM dragend can mean Escape. Only an actual OS left release authorizes detach. */
export class ExternalDockDrag {
 private active:{drag:SharedDockDrag;token:number}|null=null;private serial=0;private timer:ReturnType<typeof setTimeout>|undefined;
 constructor(private detach:(drag:SharedDockDrag,point:DesktopPoint)=>void){}
 get token(){return this.active?.token??null;}
 begin(drag:SharedDockDrag){this.cancel();this.active={drag,token:++this.serial};}
 cancel(){clearTimeout(this.timer);this.active=null;}
 domEnd(){if(this.active)this.timer=setTimeout(()=>this.cancel(),1000);}
 async release(point:DesktopPoint,bounds:()=>Promise<WindowBounds[]>,token=this.token){const active=this.active;if(!active||active.token!==token)return false;if(!Number.isFinite(point.x)||!Number.isFinite(point.y)){this.cancel();return false;}const all=await bounds();if(active!==this.active)return false;if(!all.length){this.cancel();throw new Error('Не удалось определить границы окон редактора.');}if(all.some(rect=>containsDesktopPoint(rect,point))){this.cancel();return false;}this.cancel();this.detach(active.drag,point);return true;}
}
