import {useContext} from 'react';
import {ParamPicker,ParameterSources} from './ParamPicker';
export interface SourceOption {value:string;label?:string}
/** Source-only facade of the shared value/variable editor. */
export function SourcePicker({value,options,onChange,placeholder='Выбрать источник',allowCustom=false,emptyLabel}:{value:string;options:SourceOption[];onChange:(value:string)=>void;placeholder?:string;allowCustom?:boolean;emptyLabel?:string}){
 const inherited=useContext(ParameterSources);
 const names=new Set(options.map(o=>o.value));
 const groups=inherited.map(g=>({...g,items:g.items.filter(i=>names.has(i.name))}));
 const known=new Set(groups.flatMap(g=>g.items.map(i=>i.name)));
 groups.push({title:'Источники',category:'modules',items:options.filter(o=>!known.has(o.value)).map(o=>({name:o.value,note:o.label}))});
 return <ParamPicker value={value} groups={groups} placeholder={emptyLabel??placeholder} title={placeholder} accept={next=>allowCustom||options.some(o=>o.value===next)||(!next&&emptyLabel!==undefined)} onChange={onChange}/>;
}
