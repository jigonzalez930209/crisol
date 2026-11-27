# Go reference client

Start the sidecar on stdio and apply the shared conformance fixture:

```bash
cargo build -p crisol-host
go run ./clients/go
```

`CRISOL_SIDECAR` overrides the binary path. The client uses only the Go standard
library: four-byte length prefix, JSON messages, and the 0.11 request envelope.
