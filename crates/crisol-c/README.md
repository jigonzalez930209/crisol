# crisol C ABI

`libcrisol_c` exposes the host to C, C++, Go (cgo), Zig, C#, and any language
with a C FFI. `include/crisol.h` is the hand-written header.

```c
#include "crisol.h"

CrisolHost *host = crisol_host_new(spec_json);
if (!host) { fprintf(stderr, "%s\n", crisol_last_error()); return 1; }
if (crisol_host_apply_patch(host, patch_json) != 0) { /* crisol_last_error() */ }
char *spec = crisol_host_spec(host);
/* ... */
crisol_string_free(spec);
crisol_host_free(host);
```

Build with `cargo build -p crisol-c --release`; link `-lcrisol_c`. The
host window runs on the calling thread in `crisol_host_run`; use `crisol_host_frame` for headless
tests and `crisol_host_poll_events` for the JSON event array.
