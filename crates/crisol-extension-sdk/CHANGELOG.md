# Changelog: crisol-extension-sdk

## 1.12.0

Security release.

- `read_command` returns an empty command for a null pointer or zero length instead of
  constructing a slice from address 0 (UB).
- The host now requires every extension to export `alloc`; guests that relied on the
  fixed offset 1024 must export it.
