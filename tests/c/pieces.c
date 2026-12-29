// What programs/c.terium calls. tests/run.rs makes a library of it.
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

// More than fits into registers, of all kinds and sizes.
int64_t many(int8_t a, uint8_t b, int16_t c, uint16_t d, int32_t e, uint32_t f, int64_t g, uint64_t h, bool i, int8_t j, uint16_t k,
             double l, float m, double n, float o, double p, float q, double r, float s, double t, float u) {
    return a + b + c + d + e + (int64_t)f + g + (int64_t)h + (i ? 1000 : 0) + j + k + (int64_t)(l + m + n + o + p + q + r + s + t + u);
}

int8_t low(int32_t x) { return (int8_t)x; }
uint8_t low_plain(int32_t x) { return (uint8_t)x; }
int16_t half(int32_t x) { return (int16_t)x; }
uint32_t plain(int32_t x) { return (uint32_t)x; }
uint64_t largest(void) { return UINT64_MAX; }
bool is_even(int32_t x) { return x % 2 == 0; }
float third(float x) { return x / 3; }
void nothing(void) {}

void every(int8_t *a, uint16_t *b, int32_t *c, uint64_t *d, bool *e, double *f, float *g) {
    *a = -1, *b = 65535, *c = -70000, *d = UINT64_MAX, *e = true, *f = 0.5, *g = 0.25f;
}
int32_t twice(int32_t *x, float *y) { *x *= 2, *y *= 2; return *x; }

void turn(char *data, size_t n) {
    for (size_t i = 0; i < n / 2; i++) { char c = data[i]; data[i] = data[n - 1 - i], data[n - 1 - i] = c; }
}
void fill(char *out, size_t n, char with) { memset(out, with, n); }
int64_t length_or(const char *text, int64_t other) { return text ? (int64_t)strlen(text) : other; }
const char *broken(void) { return "a\xff" "b"; }
const char *missing(void) { return NULL; }

// Something that has to be closed.
typedef struct { int32_t count; } Counter;
static int32_t open_ones = 0;
Counter *counter_open(int32_t first) {
    if (first < 0) return NULL;
    Counter *c = malloc(sizeof *c);
    c->count = first;
    __atomic_add_fetch(&open_ones, 1, __ATOMIC_SEQ_CST);
    return c;
}
int32_t counter_make(int32_t first, Counter **out) { *out = counter_open(first); return *out ? 0 : 7; }
int32_t counter_add(Counter *c, int32_t n) { return c->count += n; }
void counter_close(Counter *c) { free(c); __atomic_sub_fetch(&open_ones, 1, __ATOMIC_SEQ_CST); }
int32_t counters(void) { return __atomic_load_n(&open_ones, __ATOMIC_SEQ_CST); }

// As much stack as C may think it has.
int64_t deep(void) {
    volatile char all[6 << 20];
    for (size_t i = 0; i < sizeof all; i += 1024) all[i] = 1;
    int64_t sum = 0;
    for (size_t i = 0; i < sizeof all; i += 1024) sum += all[i];
    return sum;
}

// Waits until somebody else opens the gate, and writes only then.
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t news = PTHREAD_COND_INITIALIZER;
static int32_t is_open = 0, waiting = 0, written = 0;
static void add(int32_t *to) { pthread_mutex_lock(&lock); ++*to; pthread_cond_broadcast(&news); pthread_mutex_unlock(&lock); }
static int32_t get(int32_t *from) { pthread_mutex_lock(&lock); int32_t n = *from; pthread_mutex_unlock(&lock); return n; }
void wait_and_fill(char *out, size_t n) {
    pthread_mutex_lock(&lock);
    waiting++;
    while (!is_open) pthread_cond_wait(&news, &lock);
    pthread_mutex_unlock(&lock);
    memset(out, 'x', n);
    add(&written);
}
void open_gate(void) { add(&is_open); }
int32_t who_wait(void) { return get(&waiting); }
int32_t who_wrote(void) { return get(&written); }

// Which thread this is, as a number that no other thread has.
int64_t thread(void) { static __thread char own; return (int64_t)&own; }

static int *volatile nowhere = NULL;
void crash(void) { *nowhere = 1; }
