import {Component,createRef,type ReactNode} from 'react';
type Props={value:string;index:number;orientation:'horizontal'|'vertical';className:string;children?:ReactNode;onElement?:(element:HTMLDivElement|null,value:string)=>void;role?:string};
type Snapshot={copy:HTMLElement;left:number;top:number;width:number;height:number;oldIndex:number;currentTransform:string;currentOpacity:number;returning?:{transform:string;opacity:number};dialog?:{width:number;height:number}}|null;
/** getSnapshotBeforeUpdate captures the outgoing DOM before React replaces it.
 * The inert clone is presentation only; no live components are duplicated. */
export class MotionTabContent extends Component<Props>{
 private root=createRef<HTMLDivElement>();private outgoing:HTMLElement|null=null;private outgoingValue:string|null=null;private animations:Animation[]=[];private observer:MutationObserver|null=null;private media:MediaQueryList|null=null;private clipped:{element:HTMLElement;overflow:string}|null=null;
 private cancel=()=>{for(const animation of this.animations)animation.cancel();this.animations=[];this.outgoing?.remove();this.outgoing=null;this.outgoingValue=null;if(this.clipped){this.clipped.element.style.overflow=this.clipped.overflow;this.clipped=null;}};
 componentDidMount(){this.props.onElement?.(this.root.current,this.props.value);this.observer=new MutationObserver(this.cancel);this.observer.observe(document.documentElement,{attributes:true,attributeFilter:['style','data-editor-motion']});this.media=matchMedia('(prefers-reduced-motion: reduce)');this.media.addEventListener('change',this.cancel);}
 componentWillUnmount(){this.props.onElement?.(null,this.props.value);this.observer?.disconnect();this.media?.removeEventListener('change',this.cancel);this.cancel();}
 getSnapshotBeforeUpdate(previous:Props):Snapshot{
  const root=this.root.current;if(!root||previous.value===this.props.value||document.documentElement.dataset.editorMotion==='off'||matchMedia('(prefers-reduced-motion: reduce)').matches)return null;
  const duration=parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--editor-motion-tabSwitch-duration'));if(!duration)return null;
  const parent=root.parentElement;if(!parent)return null;const box=root.getBoundingClientRect(),origin=parent.getBoundingClientRect(),copy=root.cloneNode(true) as HTMLElement;
  const current=getComputedStyle(root),currentTransform=current.transform==='none'?'translate(0px, 0px)':current.transform,currentOpacity=Number(current.opacity);
  const matrix=current.transform==='none'?null:new DOMMatrixReadOnly(current.transform);
  const prior=this.outgoing&&this.outgoingValue===this.props.value?getComputedStyle(this.outgoing):null;
  const returning=prior?{transform:prior.transform==='none'?'translate(0px, 0px)':prior.transform,opacity:Number(prior.opacity)}:undefined;
  const canvases=root.querySelectorAll('canvas'),copies=copy.querySelectorAll('canvas');canvases.forEach((canvas,index)=>{try{copies[index]?.getContext('2d')?.drawImage(canvas,0,0);}catch{/* Tainted canvases cannot be captured. */}});
  copy.setAttribute('aria-hidden','true');copy.inert=true;copy.removeAttribute('role');copy.querySelectorAll('[id]').forEach(el=>el.removeAttribute('id'));
  const dialog=root.closest<HTMLElement>('.editor-settings-dialog'),dialogBox=dialog?.getBoundingClientRect();
  return {copy,left:box.left-origin.left-parent.clientLeft+parent.scrollLeft-(matrix?.m41??0),top:box.top-origin.top-parent.clientTop+parent.scrollTop-(matrix?.m42??0),width:box.width,height:box.height,oldIndex:previous.index,currentTransform,currentOpacity,returning,dialog:dialogBox?{width:dialogBox.width,height:dialogBox.height}:undefined};
 }
 componentDidUpdate(_previous:Props,_state:unknown,snapshot:Snapshot){
  if(_previous.value!==this.props.value){_previous.onElement?.(null,_previous.value);this.props.onElement?.(this.root.current,this.props.value);}
  if(!snapshot)return;const root=this.root.current,parent=root?.parentElement;if(!root||!parent)return;this.cancel();
  const {copy,left,top,width,height,oldIndex}=snapshot;Object.assign(copy.style,{position:'absolute',left:`${left}px`,top:`${top}px`,width:`${width}px`,height:`${height}px`,margin:'0',pointerEvents:'none',zIndex:'1'});parent.appendChild(copy);this.outgoing=copy;this.outgoingValue=_previous.value;
  const style=getComputedStyle(document.documentElement),duration=parseFloat(style.getPropertyValue('--editor-motion-tabSwitch-duration')),easing=style.getPropertyValue('--editor-motion-tabSwitch-easing').trim()||'ease-in-out',direction=this.props.index>=oldIndex?1:-1,axis=this.props.orientation==='vertical'?'Y':'X',offset=this.props.orientation==='vertical'?18:24;
  const swipe=document.documentElement.dataset.tabTransition==='swipe',distance=swipe?(axis==='Y'?root.getBoundingClientRect().height:root.getBoundingClientRect().width):offset;
  if(swipe){this.clipped={element:parent,overflow:parent.style.overflow};parent.style.overflow='hidden';}
  const entering=snapshot.returning?.transform??`translate${axis}(${direction*distance}px)`;
  const incoming=root.animate(swipe?[{transform:entering},{transform:`translate${axis}(0px)`}]:[{transform:entering,opacity:snapshot.returning?.opacity??.45},{transform:`translate${axis}(0px)`,opacity:1}],{duration,easing});
  const outgoing=copy.animate(swipe?[{transform:snapshot.currentTransform},{transform:`translate${axis}(${-direction*distance}px)`}]:[{transform:snapshot.currentTransform,opacity:snapshot.currentOpacity},{transform:`translate${axis}(${-direction*distance}px)`,opacity:0}],{duration,easing});this.animations=[incoming,outgoing];
  const dialog=root.closest<HTMLElement>('.editor-settings-dialog'),target=dialog?.getBoundingClientRect();if(dialog&&target&&snapshot.dialog&&(Math.abs(snapshot.dialog.width-target.width)>.5||Math.abs(snapshot.dialog.height-target.height)>.5)){this.animations.push(dialog.animate([{width:`${snapshot.dialog.width}px`,height:`${snapshot.dialog.height}px`},{width:`${target.width}px`,height:`${target.height}px`}],{duration,easing}));}
  outgoing.onfinish=()=>this.cancel();
 }
 render(){return <div ref={this.root} className={this.props.className} role={this.props.role}>{this.props.children}</div>;}
}
