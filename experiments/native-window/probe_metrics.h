#ifndef NATIVE_PROBE_METRICS_H
#define NATIVE_PROBE_METRICS_H
/* One producer per window; copy/reset under that window's SDL mutex. Timing
 * values are CPU wall milliseconds. -1 means a call was not observed. */
typedef struct {
    unsigned long long frames,retries,errors,acq_count,pres_count,gate_count,cfg_count;
    double acq_sum,pres_sum,gate_sum,gate_max,cfg_sum,cfg_max;
} ProbeMetrics;
static void probe_metrics_record(ProbeMetrics *m,int result,double acq,double pres,double gate,double cfg) {
    if(result>0)m->frames++;else if(result==0)m->retries++;else m->errors++;
    if(acq>=0) {m->acq_count++;m->acq_sum+=acq;}
    if(pres>=0) {m->pres_count++;m->pres_sum+=pres;}
    if(gate>=0) {m->gate_count++;m->gate_sum+=gate;if(gate>m->gate_max)m->gate_max=gate;}
    if(cfg>=0) {m->cfg_count++;m->cfg_sum+=cfg;if(cfg>m->cfg_max)m->cfg_max=cfg;}
}
#endif
