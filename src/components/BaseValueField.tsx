import type {RigObject} from '../types';
import type {BaseBindableField} from '../engine/baseBindings';
import {ScalarField} from './ScalarField';
export function BaseValueField({object,field,label,onCommit}:{object:RigObject;field:BaseBindableField;label:string;onCommit:(field:BaseBindableField,value:number|string)=>void}){
 return <label className="number-field"><span className="number-label">{label}</span><ScalarField title={label} value={object.base[field]} binding={object.baseBindings?.[field]} min={field==='opacity'?0:undefined} max={field==='opacity'?1:undefined} onCommit={value=>{if(value!==null)onCommit(field,value);}}/></label>;
}
