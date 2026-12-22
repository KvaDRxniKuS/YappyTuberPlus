#include <assert.h>
#include <math.h>
#include "probe_geometry.h"
static void check(int w,int h,float expected_w,float expected_h) {
    float v[3][8];assert(probe_triangle(w,h,0.f,v));
    float actual_w=(v[1][0]-v[0][0])*w/2.f;
    float actual_h=(v[2][1]-v[0][1])*h/2.f;
    assert(fabsf(actual_w-expected_w)<0.01f);
    assert(fabsf(actual_h-expected_h)<0.01f);
}
static void check_motion(int w,int h) {
    float zero[3][8],peak[3][8];
    assert(probe_triangle(w,h,0.f,zero));assert(probe_triangle(w,h,1.f,peak));
    float movement=(peak[2][0]-zero[2][0])*w/2.f;
    assert(fabsf(movement-160.f)<0.01f);
}
int main(void) {
    float v[3][8];assert(!probe_triangle(0,320,0.f,v));assert(!probe_triangle(480,0,0.f,v));
    check(480,320,96,128);check(1200,320,96,128);check(480,1000,96,128);
    check(60,100,96,128);check_motion(60,100);check_motion(480,320);check_motion(1200,320);
    return 0;
}
