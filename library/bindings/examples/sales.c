/* Build instructions are in ../README.md. Link against Blyx, SQLite and CBLAS. */
#include "../blyx.h"
#include <cblas.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sqlite3.h>

static int named(const uint8_t *name, size_t size, const char *expected) {
    return strlen(expected) == size && memcmp(name, expected, size) == 0;
}

static int32_t write_output(void *ctx, uint32_t channel, const uint8_t *bytes, size_t size) {
    (void)ctx;
    return fwrite(bytes, 1, size, channel ? stderr : stdout) == size ? 0 : 1;
}

static int32_t sales_call(void *ctx, const uint8_t *name, size_t name_len,
                          const blyx_argument *args, size_t count, blyx_result *out) {
    if (count != 2) return 1;
    if (named(name, name_len, "line_total")) {
        if (args[0].kind != BLYX_F64_SLICE || args[1].kind != BLYX_F64_SLICE ||
            args[0].length != args[1].length || args[0].length > INT_MAX) return 2;
        out->kind = BLYX_F64;
        out->number = args[0].length == 0 ? 0.0 :
            cblas_ddot((int)args[0].length, args[0].data, 1, args[1].data, 1);
        return 0;
    }
    if (named(name, name_len, "units_since")) {
        if (args[0].kind != BLYX_UTF8 || args[1].kind != BLYX_I64) return 2;
        sqlite3_stmt *query = ctx;
        int rc = sqlite3_bind_text64(query, 1, (const char *)args[0].data,
                                     args[0].length, SQLITE_TRANSIENT, SQLITE_UTF8);
        if (rc == SQLITE_OK) rc = sqlite3_bind_int64(query, 2, args[1].integer);
        if (rc == SQLITE_OK) rc = sqlite3_step(query);
        if (rc == SQLITE_ROW) {
            out->kind = BLYX_I64;
            out->integer = sqlite3_column_int64(query, 0);
        }
        int reset_rc = sqlite3_reset(query);
        return rc == SQLITE_ROW ? reset_rc : rc;
    }
    return 3;
}

int main(int argc, char **argv) {
    if (argc != 2) { fprintf(stderr, "usage: %s PROGRAM.blyx\n", argv[0]); return 2; }
    FILE *file = fopen(argv[1], "rb");
    if (!file) { perror(argv[1]); return 2; }
    const size_t capacity = 256 * 1024 + 1;
    uint8_t *source = malloc(capacity);
    if (!source) { fclose(file); return 2; }
    size_t length = fread(source, 1, capacity, file);
    int read_failed = ferror(file) || length == capacity;
    fclose(file);
    if (read_failed) { free(source); return 2; }

    sqlite3 *db = NULL;
    sqlite3_stmt *query = NULL;
    int rc = sqlite3_open(":memory:", &db);
    if (rc == SQLITE_OK) {
        rc = sqlite3_exec(db,
            "CREATE TABLE sales(region TEXT, id INTEGER, units INTEGER);"
            "INSERT INTO sales VALUES ('north',9007199254740992,99),"
            "('north',9007199254740993,7),('north',9007199254740994,4),"
            "('south',9007199254740993,20);", NULL, NULL, NULL);
    }
    if (rc == SQLITE_OK) {
        rc = sqlite3_prepare_v2(db,
            "SELECT COALESCE(SUM(units), 0) FROM sales WHERE region = ?1 AND id >= ?2",
            -1, &query, NULL);
    }
    if (rc == SQLITE_OK)
        rc = blyx_run_v2(source, length, 100000, query, write_output, sales_call);
    else
        fprintf(stderr, "SQLite setup failed (%d)\n", rc);
    sqlite3_finalize(query);
    sqlite3_close(db);
    free(source);
    return rc == 0 ? 0 : 1;
}
