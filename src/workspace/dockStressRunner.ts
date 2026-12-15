import type {StressRunner} from '../engine/versionCheck';
/** Keep the complete runner contract intact between diagnostics and the dock. */
export function dockStressRunner(get:()=>{stress:StressRunner}|null):StressRunner {
 return (...args)=>{const dock=get();if(!dock)throw new Error('Редактор не готов');return dock.stress(...args);};
}
