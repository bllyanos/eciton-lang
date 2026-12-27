// Counts what is allocated and not freed, by where that was. SIGUSR2 writes it to $LEAKS.
#define _GNU_SOURCE
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <signal.h>
#include <stdatomic.h>
#include <malloc.h>
#include <execinfo.h>
#include <pthread.h>
extern void *__libc_malloc(size_t),*__libc_calloc(size_t,size_t),*__libc_realloc(void*,size_t),*__libc_memalign(size_t,size_t); extern void __libc_free(void*);
#define N (1<<21)
#define D 14
typedef struct {void*p; size_t n; void*at[D];} Rec;
static Rec *t; static pthread_mutex_t m=PTHREAD_MUTEX_INITIALIZER; static __thread int in; static volatile int on; static long live,lost;
static size_t h(void*p){return ((size_t)p>>4)*0x9E3779B97F4A7C15ull>>43;}
#define DEAD ((void*)1)
static void add(void*p,size_t n){ if(!p||!on||in)return; in=1; void*b[D+2]; memset(b,0,sizeof b); backtrace(b,D+2);
 pthread_mutex_lock(&m); size_t i=h(p)&(N-1); int k=0; while(t[i].p&&t[i].p!=DEAD&&k++<4096)i=(i+1)&(N-1); if(k<4096){t[i].p=p;t[i].n=n;memcpy(t[i].at,b+2,sizeof t[i].at);live+=n;}else lost++; pthread_mutex_unlock(&m); in=0;}
static void del(void*p){ if(!p||!on||in)return; pthread_mutex_lock(&m); size_t i=h(p)&(N-1); int k=0; while(t[i].p&&k++<8192){ if(t[i].p==p){t[i].p=DEAD;live-=t[i].n; size_t j=(i+1)&(N-1); if(!t[j].p) while(t[i].p==DEAD){t[i].p=0;i=(i-1)&(N-1);} break;} i=(i+1)&(N-1);} pthread_mutex_unlock(&m);}
void*malloc(size_t n){void*p=__libc_malloc(n);add(p,n);return p;}
void*calloc(size_t a,size_t b){void*p=__libc_calloc(a,b);add(p,a*b);return p;}
void free(void*p){del(p);__libc_free(p);}
void*realloc(void*p,size_t n){del(p);void*q=__libc_realloc(p,n);add(q,n);return q;}
int posix_memalign(void**o,size_t a,size_t n){*o=__libc_memalign(a,n);add(*o,n);return *o?0:12;}
void*aligned_alloc(size_t a,size_t n){void*p=__libc_memalign(a,n);add(p,n);return p;}
void*memalign(size_t a,size_t n){return aligned_alloc(a,n);}
static void*dumper(void*x){ sigset_t s; sigemptyset(&s); sigaddset(&s,SIGUSR2); int g; in=1; for(;;){ sigwait(&s,&g); char f[300]; static int c; snprintf(f,300,"%s.tmp",getenv("LEAKS")); FILE*o=fopen(f,"w"); pthread_mutex_lock(&m); fprintf(o,"%ld %ld\n",live,lost); for(size_t i=0;i<N;i++) if(t[i].p&&t[i].p!=DEAD){fprintf(o,"%zu",t[i].n); for(int k=0;k<D;k++) if(t[i].at[k]) fprintf(o," %p",t[i].at[k]); fprintf(o,"\n");} pthread_mutex_unlock(&m); fclose(o); char g2[300]; snprintf(g2,300,"%s.%d",getenv("LEAKS"),c++); rename(f,g2);} }
__attribute__((constructor)) static void go(){ if(!getenv("LEAKS"))return; in=1; void*b[4]; backtrace(b,4); t=__libc_calloc(N,sizeof(Rec)); sigset_t s; sigemptyset(&s); sigaddset(&s,SIGUSR2); pthread_sigmask(SIG_BLOCK,&s,0); pthread_t q; pthread_create(&q,0,dumper,0); in=0; on=1; }
