import {test,expect} from "@playwright/test";
import {createDemoPreset} from "../../src/data/demoPreset";
import {needsReport} from "../../src/engine/coreFeatures";
import {signatureOf,parameterHint} from "../../src/engine/signatures";
test("directional smooth requires core 29, including nested calls but not inner commas",()=>{
 const report=(script:string)=>{const p=createDemoPreset();p.globals=script;p.objects=[];return needsReport(p);};
 for(const script of ["a = smooth(mouse.x,15,40)","a = smooth(max(mouse.x, 0), 15, 40)","a = smooth(smooth(mouse.x,15,40), 12)"]){expect(report(script).reasons.some(r=>r.since===29)).toBe(true);}
 for(const script of ["a = smooth(mouse.x,15)","a = smooth(max(mouse.x, 0), 15)",'// smooth(a,15,40)\na = 1','text = "smooth(a,15,40)"'])expect(report(script).reasons.some(r=>r.since===29)).toBe(false);
});
test("smooth signature documents optional upward halflife",()=>{
 expect(signatureOf("smooth")).toBe("smooth(target, downMs, upMs?)");expect(parameterHint("smooth",2)).toContain("необязательный");
});
