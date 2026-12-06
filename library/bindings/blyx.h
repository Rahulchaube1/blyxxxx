#ifndef BLYX_EMBED_H
#define BLYX_EMBED_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

/* Borrowed buffers are length-delimited. A callback returns zero on success. */
typedef int32_t (*blyx_sink)(void *ctx, uint32_t channel, const uint8_t *bytes, size_t len);
typedef int32_t (*blyx_unary)(void *ctx, const uint8_t *name, size_t len, double x, double *result);
uint32_t blyx_abi_version(void);
/* channel 0 is UTF-8 output, 1 is diagnostics. host may be NULL.
   Return codes: 0 success, 1 parse error, 2 invalid input, 3 execution error. */
int32_t blyx_run_v1(const uint8_t *source, size_t len, uint64_t step_limit,
                    void *ctx, blyx_sink output, blyx_unary host);
#ifdef __cplusplus
}
#endif
#endif
