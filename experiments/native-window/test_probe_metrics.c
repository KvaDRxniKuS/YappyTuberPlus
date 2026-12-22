#include <assert.h>
#include <math.h>
#include "probe_metrics.h"
int main(void) {
    ProbeMetrics m={0};
    probe_metrics_record(&m,1,0.02,5.0,1.5,-1);
    probe_metrics_record(&m,0,3.0,-1,8.0,12.0);
    probe_metrics_record(&m,-1,-1,-1,0.5,2.0);
    assert(m.frames==1 && m.retries==1 && m.errors==1);
    assert(m.acq_count==2 && fabs(m.acq_sum-3.02)<0.00001);
    assert(m.pres_count==1 && m.pres_sum==5.0);
    assert(m.gate_count==3 && m.gate_sum==10.0 && m.gate_max==8.0);
    assert(m.cfg_count==2 && m.cfg_sum==14.0 && m.cfg_max==12.0);
    return 0;
}
