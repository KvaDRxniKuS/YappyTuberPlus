/** A moved panel must bootstrap independently in its destination window. */
export function panelSnapshotKey(host:string,panel:string){return JSON.stringify([host,panel]);}
