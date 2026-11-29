/* crisol C ABI. MIT OR Apache-2.0. */
#ifndef CRISOL_H
#define CRISOL_H

#ifdef __cplusplus
extern "C" {
#endif

#include <stdint.h>

typedef struct CrisolHost CrisolHost;

/* Create a host from a versioned HostSpec JSON document. Returns NULL on error. */
CrisolHost *crisol_host_new(const char *spec_json);
/*
 * Free a host.
 *
 * The handle is owned by one thread at a time. Do not call this while another thread is
 * inside `crisol_host_run`, `crisol_host_frame`, or any other call on the same handle:
 * the handle is not reference counted and freeing it under a running call is a
 * use-after-free. Stop the run loop first.
 */
void crisol_host_free(CrisolHost *host);

/* Apply a JSON-pointer patch. Returns 0 on success, -1 on error. */
int crisol_host_apply_patch(CrisolHost *host, const char *patch_json);
/* The current spec as a newly allocated UTF-8 string. */
char *crisol_host_spec(CrisolHost *host);
/* Drain events as a newly allocated JSON array. */
char *crisol_host_poll_events(CrisolHost *host);
/* Run one headless frame and return its events as a JSON array. */
char *crisol_host_frame(CrisolHost *host);
/* Open the native window on the calling thread. Returns 0 on success. */
int crisol_host_run(CrisolHost *host);

/* Arrow C Data Interface (arrow/c/abi.h). The import consumes `array`. */
struct ArrowArray;
struct ArrowSchema;
/* Register a dataset from Arrow. Returns 0 on success. */
int crisol_host_set_dataset_arrow(CrisolHost *host, const char *name,
                                  struct ArrowArray *array,
                                  const struct ArrowSchema *schema);
/* Export a dataset to Arrow; the caller owns and releases both structs. */
int crisol_host_dataset_arrow(CrisolHost *host, const char *name,
                              struct ArrowArray *array,
                              struct ArrowSchema *schema);

/* The JSON Schema for HostSpec, newly allocated. */
char *crisol_host_schema(void);
/* The ABI version. */
const char *crisol_host_version(void);
/* Free a string returned by this library. */
void crisol_string_free(char *text);
/* The last error for this thread. Valid until the next library call. */
const char *crisol_last_error(void);

#ifdef __cplusplus
}
#endif

#endif
