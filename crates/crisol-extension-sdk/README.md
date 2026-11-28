# crisol-extension-sdk

Typed guest API for Crisol WebAssembly extensions. It wraps the small
`workbench.host_*` import namespace and leaves the module ABI explicit.

```rust
use crisol_extension_sdk::{Contribution, register};

#[unsafe(no_mangle)]
pub extern "C" fn init() -> i32 {
    register(Contribution::Command, r#"{"id":"hello.run","title":"Hello"}"#);
    0
}
```
