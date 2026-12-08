import {test,expect} from "@playwright/test";
import {createDemoPreset} from "../../src/data/demoPreset";
import {needsReport} from "../../src/engine/coreFeatures";
import {signatureOf} from "../../src/engine/signatures";
test("avg is known and requires core 30 even inside smooth",()=>{
 for(const script of ["a = avg(1,2,3)","a = smooth(avg(1,2,3),40)","a = avg(-5)"]){
  const preset=createDemoPreset();preset.objects=[];preset.globals=script;
  const report=needsReport(preset);expect(report.needs).toBe(30);expect(report.unknown).toEqual([]);
 }
 expect(signatureOf("avg")).toBe("avg(a, …)");
});
