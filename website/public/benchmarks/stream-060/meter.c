#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>

int main(void) {
    int64_t previous = 0, jumps = 0, distance = 0;
    for (int64_t i = 0; i < 10000000; ++i) {
        int64_t current = (previous + 37) % 1024;
        int64_t delta = current - previous;
        if (delta < 0) delta = -delta;
        if (delta > 500) ++jumps;
        distance += delta;
        previous = current;
    }
    printf("%" PRId64 "\n%" PRId64 "\n", jumps, distance);
    return 0;
}
