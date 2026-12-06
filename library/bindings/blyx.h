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

/* The v1 entry point and ABI version query remain available to existing hosts.
   The v2 entry point accepts any number of typed arguments and returns a scalar. */
enum blyx_value_kind {
    BLYX_UNIT = 0, BLYX_BOOL = 1, BLYX_I64 = 2, BLYX_F64 = 3,
    BLYX_UTF8 = 4, BLYX_F64_SLICE = 5
};
typedef struct {
    uint32_t kind;
    int64_t integer;
    double number;
    const void *data;
    size_t length; /* bytes for UTF8, doubles for F64_SLICE */
} blyx_argument;
typedef struct {
    uint32_t kind; /* UNIT, BOOL (integer 0 or 1), I64, or F64 */
    int64_t integer;
    double number;
} blyx_result;
/* Name and all arguments are read-only and borrowed until this callback returns.
   Names and strings are length-delimited. Only access the fields for the given kind. */
typedef int32_t (*blyx_typed_host)(void *ctx, const uint8_t *name, size_t name_len,
                                  const blyx_argument *args, size_t nargs, blyx_result *out);
int32_t blyx_run_v2(const uint8_t *source, size_t len, uint64_t step_limit,
                    void *ctx, blyx_sink output, blyx_typed_host host);
#ifdef __cplusplus
}
#endif
#endif
