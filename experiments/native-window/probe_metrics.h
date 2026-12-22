#ifndef NATIVE_PROBE_METRICS_H
#define NATIVE_PROBE_METRICS_H
/* One producer per window; copy/reset under that window's SDL mutex. Timing
 * values are CPU wall milliseconds. -1 means a call was not observed. */
typedef struct {
    unsigned long long frames,retries,errors,acq_count,pres_count,gate_count,cfg_count;
    double acq_sum,pres_sum,gate_sum,gate_max,cfg_sum,cfg_max;
    unsigned long long gap_count,gap_bins[256];
    double gap_sum,gap_max;
} ProbeMetrics;
static void probe_metrics_record(ProbeMetrics *m,int result,double acq,double pres,double gate,double cfg) {
    if(result>0)m->frames++;else if(result==0)m->retries++;else m->errors++;
    if(acq>=0) {m->acq_count++;m->acq_sum+=acq;}
    if(pres>=0) {m->pres_count++;m->pres_sum+=pres;}
    if(gate>=0) {m->gate_count++;m->gate_sum+=gate;if(gate>m->gate_max)m->gate_max=gate;}
    if(cfg>=0) {m->cfg_count++;m->cfg_sum+=cfg;if(cfg>m->cfg_max)m->cfg_max=cfg;}
}
/* Half-millisecond buckets up to 127.5ms, then an explicit overflow bin.
 * A gap spans consecutive successful draw completions for the same window. */
static void probe_metrics_gap(ProbeMetrics *m,double ms) {
    if(!(ms>=0))return;
    unsigned int bin=ms>=127.5?255:(unsigned int)(ms*2.0);
    m->gap_bins[bin]++;m->gap_count++;m->gap_sum+=ms;if(ms>m->gap_max)m->gap_max=ms;
}
/* Nearest-rank p95 upper bucket bound; -1=no observations, -2=overflow. */
static double probe_gap_p95_upper(const ProbeMetrics *m) {
    if(!m->gap_count)return -1;
    unsigned long long rank=(m->gap_count/100)*95+((m->gap_count%100)*95+99)/100;
    unsigned long long sum=0;
    for(unsigned int i=0;i<256;i++) {
        sum+=m->gap_bins[i];if(sum>=rank)return i==255?-2:(double)(i+1)/2.0;
    }
    return -1;
}
#endif
