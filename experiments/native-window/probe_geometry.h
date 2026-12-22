#ifndef NATIVE_TEST_PROBE_GEOMETRY_H
#define NATIVE_TEST_PROBE_GEOMETRY_H
/* Project a fixed-size logical scene into the window. A small viewport clips
 * the shape instead of changing scene size, travel, or animation speed. */
static int probe_triangle(int width,int height,float phase,float out[3][8]) {
    if(width<=0 || height<=0 || !out) return 0;
    const float halfwidth=48.f,halfheight=64.f;
    const float travel=160.f;
    float center=(float)width*0.5f+phase*travel;
    float mid=(float)height*0.5f;
    float l=center-halfwidth,r=center+halfwidth,t=mid-halfheight,b=mid+halfheight;
    const float vertices[3][8]={
        {l/(float)width*2.f-1.f,1.f-b/(float)height*2.f,0.9f,0.3f,0.2f,1.f,0,0},
        {r/(float)width*2.f-1.f,1.f-b/(float)height*2.f,0.2f,0.8f,0.4f,1.f,0,0},
        {center/(float)width*2.f-1.f,1.f-t/(float)height*2.f,0.2f,0.4f,0.9f,1.f,0,0}};
    for(int i=0;i<3;i++)for(int j=0;j<8;j++)out[i][j]=vertices[i][j];
    return 1;
}
#endif
