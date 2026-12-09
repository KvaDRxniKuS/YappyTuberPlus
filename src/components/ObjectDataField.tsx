import type {RigObject} from '../types';
import {OBJECT_DATA_FIELDS, readObjectData, setObjectData, type ObjectDataPath} from '../engine/objectData';
import {ScalarField} from './ScalarField';

/** The same field accepts either a literal or a searchable source. */
export function ObjectDataField({object,path,label,suffix,onChange}:{object:RigObject;path:ObjectDataPath;label:string;suffix?:string;onChange:(object:RigObject)=>void}){
 const value=readObjectData(object,path);
 if(value===undefined)return null;
 const [min,max]=OBJECT_DATA_FIELDS[path];
 return <label className="number-field"><span className="number-label">{label}{suffix&&` (${suffix})`}</span>
  <ScalarField value={value} binding={object.dataBindings?.[path]} min={min} max={max} title={label} onCommit={next=>{if(next!==null)onChange(setObjectData(object,path,next));}}/>
 </label>;
}
