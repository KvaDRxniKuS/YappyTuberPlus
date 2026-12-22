#include <assert.h>
#include <math.h>
#include "probe_metrics.h"
#include "probe_mode.h"
#include "native_backend.h"
int main(void) {
    assert(probe_mode_parse(NULL)==PROBE_INVALID);
    assert(probe_mode_parse("--parallel-invalid")==PROBE_INVALID);
    assert(probe_mode_parse("--serial")==PROBE_SERIAL);
    assert(!probe_mode_parallel(probe_mode_parse("--serial")) && !probe_mode_isolated(probe_mode_parse("--serial")));
    assert(probe_mode_parse("--parallel")==PROBE_PARALLEL_ISOLATED);
    assert(probe_mode_parallel(probe_mode_parse("--parallel")) && probe_mode_isolated(probe_mode_parse("--parallel")));
    assert(probe_mode_parse("--parallel-shared")==PROBE_PARALLEL_SHARED);
    assert(probe_mode_parallel(probe_mode_parse("--parallel-shared")) && !probe_mode_isolated(probe_mode_parse("--parallel-shared")));
    assert(probe_mode_parse("--parallel-dx12")==PROBE_PARALLEL_DX12);
    assert(probe_mode_parallel(probe_mode_parse("--parallel-dx12")) && probe_mode_isolated(probe_mode_parse("--parallel-dx12")) && probe_mode_dx12(probe_mode_parse("--parallel-dx12")));
    assert(!probe_mode_dx12(probe_mode_parse("--parallel")) && !probe_mode_dx12(probe_mode_parse("--parallel-shared")));
    assert(native_backend_parse(NULL)==NATIVE_BACKEND_AUTO && native_backend_parse("")==NATIVE_BACKEND_AUTO);
    assert(native_backend_parse("auto")==NATIVE_BACKEND_AUTO && native_backend_parse("dx12")==NATIVE_BACKEND_DX12);
    assert(native_backend_parse("DX12")==NATIVE_BACKEND_INVALID && native_backend_parse("other")==NATIVE_BACKEND_INVALID);
    ProbeMetrics m={0};
    probe_metrics_record(&m,1,0.02,5.0,1.5,-1);
    probe_metrics_record(&m,0,3.0,-1,8.0,12.0);
    probe_metrics_record(&m,-1,-1,-1,0.5,2.0);
    assert(m.frames==1 && m.retries==1 && m.errors==1);
    assert(m.acq_count==2 && fabs(m.acq_sum-3.02)<0.00001);
    assert(m.pres_count==1 && m.pres_sum==5.0);
    assert(m.gate_count==3 && m.gate_sum==10.0 && m.gate_max==8.0);
    assert(m.cfg_count==2 && m.cfg_sum==14.0 && m.cfg_max==12.0);
    assert(probe_gap_p95_upper(&m)==-1);
    for(int i=0;i<19;i++)probe_metrics_gap(&m,20.1);
    probe_metrics_gap(&m,80.0);
    assert(m.gap_count==20 && probe_gap_p95_upper(&m)==20.5 && m.gap_max==80.0);
    ProbeMetrics large={0};probe_metrics_gap(&large,200.0);
    assert(probe_gap_p95_upper(&large)==-2 && large.gap_max==200.0);
    probe_metrics_gap(&large,-1);assert(large.gap_count==1);
    return 0;
}
