# Auditoría Integral de Seguridad — `crisol`

- **Repositorio:** `crisol` v1.13.0 (`crisol-core` v1.3.0)
- **Fecha de análisis:** 2026-11-29
- **Alcance:** Auditoría estática línea por línea de los 22 crates del workspace e independientes (`crisol`, `crisol-core`, `crisol-host`, `crisol-remote`, `crisol-agent`, `crisol-extensions`, `crisol-extension-sdk`, `crisol-c`, `crisol-python`, `crisol-wasm`, `crisol-viewer`, `crisol-geo`, `crisol-plot`, `crisol-plot-core`, `crisol-plot-render`, `crisol-ui-kit`, `crisol-chem-core`, `crisol-chem-model`, `crisol-chem2d`, `crisol-mol3d`, `crisol-headless`, `crisol-platform-probe`), además de `web/`, `clients/go/`, `fuzz/`, `.github/workflows/` y `deny.toml`.
- **Naturaleza del documento:** Solo diagnóstico y recomendaciones defensivas. No se modificó ningún archivo fuente del proyecto.

---

## 1. Alcance y Fronteras de Confianza

La arquitectura de `crisol` expone múltiples superficies de ataque entre entradas no confiables (red, IPC, MCP, archivos científicos, plugins WASM, FFI nativo) y el núcleo de renderizado/estado:

```mermaid
flowchart LR
    NET["Cliente WebSocket / Browser"] -->|"WS binario sin auth (SEC-01, SEC-16, SEC-27)"| REM["crisol-remote"]
    LLM["Agente LLM / Cliente MCP"] -->|"JSON-RPC stdio (SEC-07, SEC-15, SEC-25)"| AGT["crisol-agent"]
    WASM["Extensión .wasm / Component"] -->|"Host ABI / Wasmtime (SEC-04, SEC-08..11)"| EXT["crisol-extensions"]
    FFI["C / Python / Go Host"] -->|"C ABI / PyCapsule / Pipes (SEC-02, SEC-03, SEC-12, SEC-14)"| HOST["crisol-host"]
    FILES["Zarr / XLSX / CIF / SMILES / SVG / JSON"] -->|"Parsers y Conectores (SEC-05, SEC-19..23)"| CORE["crisol-core / viewer / chem / plot"]
    REM --> HOST
    AGT --> HOST
    EXT --> HOST
    CORE --> GPU["Renderizado 2D/3D / wgpu / Export (SEC-18, SEC-24, SEC-40)"]
    CICD["GitHub Actions / Workflows"] -->|"inputs.theme / tokens (SEC-06, SEC-45)"| REL["crates.io / PyPI / npm"]
```

---

## 2. Resumen Ejecutivo y Matriz de Hallazgos

| Severidad | Cantidad | IDs |
|---|---:|---|
| **Crítica** | 5 | `SEC-01` – `SEC-05` |
| **Alta** | 19 | `SEC-06` – `SEC-24` |
| **Media** | 21 | `SEC-25` – `SEC-45` |
| **Baja** | 11 | `SEC-46` – `SEC-56` |
| **Informativa** | 2 | `SEC-57` – `SEC-58` |
| **Total** | **58** | `SEC-01` – `SEC-58` |

### Índice Completo de Hallazgos

| ID | Severidad | Componente | CWE | Título |
|---|---|---|---|---|
| `SEC-01` | **Crítica** | `crisol-remote` | CWE-306, CWE-862, CWE-319 | Ejecución remota de comandos y mutación de estado sin autenticación sobre `ws://` |
| `SEC-02` | **Crítica** | `crisol-c` | CWE-415, CWE-416 | Double-Free / Use-After-Free por violación del contrato Arrow C Data Interface |
| `SEC-03` | **Crítica** | `crisol-python` | CWE-125, CWE-843, CWE-248 | Lectura OOB en heap y pánico FFI mediante `PyCapsule` Arrow desacopladas |
| `SEC-04` | **Crítica** | `crisol-extensions` | CWE-835, CWE-770 | `ComponentRuntime` (Wasmtime) sin límites de CPU (fuel/epoch) ni memoria/tablas |
| `SEC-05` | **Crítica** | `crisol-core` | CWE-22, CWE-73, CWE-770 | Path Traversal y lectura ilimitada en `read_zarr` vía `dimension_separator` |
| `SEC-06` | **Alta** | `.github/workflows` | CWE-78, CWE-829 | Inyección shell vía `${{ inputs.theme }}` (incl. self-hosted) y acciones mutables |
| `SEC-07` | **Alta** | `crisol-agent` | CWE-285, CWE-863 | Evasión de autorización de comandos y suplantación UI vía `apply_patch` |
| `SEC-08` | **Alta** | `crisol-extensions` | CWE-347, CWE-494, CWE-59 | Evasión de `SignatureVerifier` omitiendo `"signature"`, symlinks y downgrade |
| `SEC-09` | **Alta** | `crisol-extensions` | CWE-770, CWE-789 | Evasión de límite WASM provocando hasta 64 GiB OOM en host vía `host_log` |
| `SEC-10` | **Alta** | `crisol-extensions` | CWE-203, CWE-367, CWE-789 | Lectura de 2 GiB pre-chequeo, oráculo de existencia sin permisos y TOCTOU en `host_read_file` |
| `SEC-11` | **Alta** | `crisol-extensions` / `sdk` | CWE-787, CWE-476 | Sobrescritura de `.rodata`/`.data` en offset `1024` y UB por puntero nulo en `alloc` |
| `SEC-12` | **Alta** | `crisol-c` | CWE-248, CWE-755 | Pánico no capturado en `extern "C"` durante acceso o teardown de TLS |
| `SEC-13` | **Alta** | `crisol-core` | CWE-94 | Inyección de código Python y Rust en exportadores de `CommandJournal` |
| `SEC-14` | **Alta** | `clients/go` | CWE-770, CWE-789 | Preasignación de hasta 4 GiB sin límite desde prefijo `uint32` en `readFrame` |
| `SEC-15` | **Alta** | `crisol-agent` | CWE-770, CWE-400 | Lectura `stdin.lock().lines()` sin límite de tamaño provocando OOM en `serve_stdio` |
| `SEC-16` | **Alta** | `crisol-remote` | CWE-400, CWE-770 | Agotamiento permanente de conexiones y fijación de ~2 GiB RAM (`set_read_timeout(None)`) |
| `SEC-17` | **Alta** | `crisol-remote` / `host` | CWE-770, CWE-400 | Crecimiento ilimitado de `Host.datasets` vía `SetData` provocando OOM remoto |
| `SEC-18` | **Alta** | `plot-core` / `render` / `py` | CWE-789, CWE-190 | Asignación multi-GB sin cota en `render_plot` / PNG y overflow `u32` en `draw_text` |
| `SEC-19` | **Alta** | `crisol-viewer` / `core` | CWE-409, CWE-770 | Bombas ZIP en `.xlsx`/`.ods` y explosión de memoria por hojas dispersas |
| `SEC-20` | **Alta** | `core` / `plot-core` / `chem2d` | CWE-674 | Desbordamientos de pila (`SIGSEGV`) por recursión sin cota en parsers y árboles |
| `SEC-21` | **Alta** | `core` / `viewer` / `chem2d` | CWE-502, CWE-129, CWE-835 | Evasión de invariantes en `Deserialize` (ciclos `History`, OOB, `BondId.slot` OOM) |
| `SEC-22` | **Alta** | `plot-core` / `chem2d` / `mol3d` | CWE-190, CWE-835 | Overflow `i64` en `axis.rs` (`2^64` iters) y bucles infinitos IEEE-754 en renderers |
| `SEC-23` | **Alta** | `crisol-mol3d` | CWE-407, CWE-789, CWE-190 | Amplificación $O(M^2)$ en `parse_cif`, colisión espacial $\binom{N}{2}$ y DFS exponencial |
| `SEC-24` | **Alta** | `crisol-plot` / `mol3d` | CWE-772, CWE-400 | Fuga VRAM 60 Hz en `Renderer::Gpu`, colisión de IDs y pánicos de límites `wgpu` |
| `SEC-25` | **Media** | `crisol-agent` / `core` | CWE-294, CWE-863 | Token de confirmación rejugable, botones destructivos omitidos y comandos deshabilitados |
| `SEC-26` | **Media** | `crisol-agent` | CWE-208 | Fuga de longitud del secreto por tiempo en `constant_time_eq` |
| `SEC-27` | **Media** | `crisol-remote` | CWE-346, CWE-350, CWE-436 | Handshake HTTP/WS incompleto, falta de chequeo `Host`, `Origin` duplicado y `"null"` |
| `SEC-28` | **Media** | `clients/go` | CWE-426, CWE-78, CWE-200 | Resolución relativa al CWD (`../..`), `CRISOL_SIDECAR` sin validar y fuga de entorno |
| `SEC-29` | **Media** | `crisol-host` / `core` | CWE-400, CWE-770 | Crecimiento ilimitado del spec, clonado $O(N^2)$ y deadlock de protocolo > 64 MiB |
| `SEC-30` | **Media** | `crisol-python` | CWE-20, CWE-674 | `NativeWorkbench::apply_patch` evade `MAX_SPEC_DEPTH`/`SPEC_VERSION` y desincroniza estado |
| `SEC-31` | **Media** | `crisol-python` | CWE-835, CWE-400 | Congelamiento del hilo UI por reentrancia en `drain_posts` y `step(frames)` sin señal |
| `SEC-32` | **Media** | `crisol-host` / `core` | CWE-400, CWE-367 | Lecturas `read_to_string` sin límite en `Host::load` y cargadores de sesión/manifiestos |
| `SEC-33` | **Media** | `crisol-core` | CWE-732, CWE-276 | Permisos `0o644`/`0o755` legibles localmente en `atomic_write_with` y `SessionPaths` |
| `SEC-34` | **Media** | `crisol-core` | CWE-369, CWE-190 | Pánico de división por cero (`chunks: [0]`) y overflow en `shape.iter().product()` en Zarr |
| `SEC-35` | **Media** | `crisol-core` | CWE-248 | Pánico por corte de bytes a mitad de carácter UTF-8 en `Theme::from_vscode_json` |
| `SEC-36` | **Media** | `extensions` / `sdk` / `core` | CWE-22, CWE-686, CWE-694 | Prefijos inseguros en `Capability::parse`, UI de permisos rota, hijacking y ABI `host_log` |
| `SEC-37` | **Media** | `crisol-core` | CWE-400, CWE-770 | Cuelgue infinito de CPU en SQLite (sin `progress_handler`) y OOM en `hex(blob)` |
| `SEC-38` | **Media** | `core` / `viewer` / `ui-kit` | CWE-409, CWE-776, CWE-400 | Bombas Parquet/CSV/YAML/SVGZ y re-parseo completo a 60 FPS en `ViewerRegistry` |
| `SEC-39` | **Media** | `geo` / `core` / `plot` / `src` | CWE-190, CWE-369, CWE-789 | Overflows aritméticos/shift en `TileGrid`, `MinMaxPyramid`, `query_v2`, `decimate`, `Surface`, `IconGrid` |
| `SEC-40` | **Media** | `host` / `plot` / `ui-kit` | CWE-20, CWE-116, CWE-682 | Geometría extrema, `NaN` en `clamp()`, `SettingsSchema` invertido, PDF/SVG rotos, `Ellipse` |
| `SEC-41` | **Media** | `chem2d` / `chem-core` | CWE-190, CWE-407 | Pánico al negar `charge = -128` en `to_smiles` y complejidad $O(N^2)$ en parsers/layout |
| `SEC-42` | **Media** | `crisol-ui-kit` | CWE-1236, CWE-116 | Inyección de fórmulas de hoja de cálculo y delimitadores en `copy_tsv` / `copy_markdown` |
| `SEC-43` | **Media** | `wasm` / `web` / `c` | CWE-20, CWE-346, CWE-377 | Framing WS JS sin validar, `postMessage('*')` sin `origin`, `0.0.0.0:8011` y `/tmp` predecible |
| `SEC-44` | **Media** | `crisol-c` | CWE-416, CWE-758 | Riesgo UAF concurrente en `crisol_host_run` y falta de chequeo `.is_aligned()` en FFI |
| `SEC-45` | **Media** | `deny.toml` / `ci.yml` | CWE-1104 | `all-features = false` omite dependencias opcionales y CI no audita lockfiles WASM/Web |
| `SEC-46` | **Baja** | `clients/go` | CWE-404, CWE-459 | `os.Exit(1)` omite `defer`, filtrando procesos `crisol` y archivos temporales |
| `SEC-47` | **Baja** | `host` / `mol3d` / `chem2d` | CWE-770, CWE-400 | Crecimiento sin cota de `ActionQueue`, `toasts` headless, `Mol3dViewer` e `History` |
| `SEC-48` | **Baja** | `crisol-remote` | CWE-400 | Ignorar bits `FIN`/`RSV` de RFC 6455 y amplificación ~6× de RAM por frame |
| `SEC-49` | **Baja** | `crisol-agent` / `core` | CWE-778, CWE-214, CWE-532 | Colisión en `names`, `Automation::replay` sin permisos, `CRISOL_CONFIRM` y `Debug` de token |
| `SEC-50` | **Baja** | `crisol-python` / `core` | CWE-190, CWE-195 | Conversión silenciosa `u64 as i64` con cambio de signo en columnas NumPy/Arrow |
| `SEC-51` | **Baja** | `crisol-geo` | CWE-319, CWE-918 | `TileGrid::url` no exige `https://` ni bloquea esquemas/hosts peligrosos |
| `SEC-52` | **Baja** | `crisol-core` | CWE-400, CWE-772 | `JobQueue::spawn` crea hilos OS sin pool acotado ni limpieza de `JoinHandle` |
| `SEC-53` | **Baja** | `crisol-core` / `ui-kit` | CWE-502, CWE-400 | Amplificación $2^k$ en `Layout`, `Project::load` sin normalizar y overflow en índices UI |
| `SEC-54` | **Baja** | `crisol-chem2d` | CWE-93, CWE-116 | Inyección de saltos de línea / `$$$$` SDF y desbordamiento de columnas V2000 (`>= 1000`) |
| `SEC-55` | **Baja** | `wasm` / `web` / `probe` | CWE-248, CWE-362 | Pánico `RefCell` en `WebWorkbench`, doble `start`, tarball `0.1.3` y cierre prematuro |
| `SEC-56` | **Baja** | `fuzz` / `crisol-c` | CWE-377, CWE-391 | `/tmp/crisol-fuzz-<pid>` predecible y pérdida de `crisol_last_error()` en `text()` |
| `SEC-57` | **Info** | `src` / `viewer` | CWE-400, CWE-694, CWE-1007 | Expansión total en DevTools, colisión de caché `name:len` y texto Bidi crudo en `Agent` |
| `SEC-58` | **Info** | Workspace / `chem` / `mol3d` | CWE-710, CWE-682 | Brechas de lints en crates satélite, `Element(u8)` sin validar y bug `origin.x` en `SpatialGrid` |

---

## 3. Controles Positivos Existentes y Análisis del Crash de Fuzzing

### Controles de Seguridad Positivos Verificados
- **Prohibición de `unsafe` en Rust puro:** La raíz (`Cargo.toml:135`) y los crates `crisol-core`, `crisol-plot-core`, `crisol-plot-render`, `crisol-plot`, `crisol-ui-kit`, `crisol-viewer`, `crisol-geo`, `crisol-chem-core`, `crisol-chem-model`, `crisol-chem2d`, `crisol-mol3d` y `crisol-headless` imponen `#![forbid(unsafe_code)]` o `unsafe_code = "forbid"`, confinando `unsafe` a `crisol-c`, `crisol-python` y `crisol-extension-sdk`.
- **Disciplina contra pánicos:** El workspace aplica `unwrap_used = "deny"`, `expect_used = "deny"` y `panic = "deny"` (aunque faltan `indexing_slicing` y `string_slice`, y algunos crates satélite no heredan `[lints] workspace = true`).
- **SQLite en modo solo lectura:** `crates/crisol-core/src/data/sqlite.rs` abre bases de datos con `SQLITE_OPEN_READ_ONLY` (sin `SQLITE_OPEN_URI`) y verifica `statement.readonly()`.
- **Escape de texto en SVG y bloqueo de archivos locales en `usvg`:** Los escritores SVG (`crisol-chem2d/src/export.rs:204-209`, `crisol-plot/src/plot/export.rs:99-104`, `crisol-plot-render/src/svg.rs:135-141`) escapan `&`, `<`, `>`, `"`, y `icons::rasterize` anula `resolve_string` para bloquear `href` de archivos locales.
- **Límites en decodificación raster:** `crisol-viewer/src/viewer/registry.rs:100-110` configura `image::Limits` (`16384x16384`, `512 MiB` `max_alloc`) antes de decodificar PNG/JPEG.
- **Allowlist en locales:** `crisol-core/src/locale.rs:70-77` restringe nombres de locale a `[A-Za-z0-9_-]{1,32}`.
- **Sin XXE en CDXML:** `crisol-chem2d/src/cdxml.rs:106-135` usa escaneo plano de subcadenas sin procesador DTD.

### Análisis Forense de `fuzz/artifacts/plot/crash-23ff9293ed445bbdda52fc22db57bcf70d64b3a7`
- **Artefacto:** `fuzz/artifacts/plot/crash-23ff9293ed445bbdda52fc22db57bcf70d64b3a7` (9 bytes: `06 00 00 00 00 00 00 00 0b`).
- **Causa raíz original:** En `fuzz/fuzz_targets/plot.rs:28-32`, `number(data, 0)` leía `f64::from_bits(6) ≈ 2.964e-323` y `number(data, 8)` leía `f64::from_bits(11) ≈ 5.435e-323` (ambos subnormales positivos finitos). Antes del commit `6711ac8`, `nice_step(span, target)` calculaba `raw = 2.47e-323 / 12.857`, que sufría underflow a `0.0`, generando `step = 0.0` y saturando `tick_decimals` a `usize::MAX` hasta provocar pánico en `format!("{:.decimals$}", 0.0)` y división por `0.0`.
- **Estado actual:** La ruta específica de underflow subnormal **está parcheada** en `crates/crisol-plot-core/src/axis.rs:106-124, 236-242, 354` (guardando `!raw.is_finite() || raw <= 0.0` y `.min(16)` en `tick_decimals`). Sin embargo, el artefacto quedó en el repositorio y `fuzz/fuzz_targets/plot.rs:18, 31` recorta las entradas a `[-1e12, 1e12]` probando solo `Scale::Linear`, lo que dejó oculto el desbordamiento entero `i64` activo documentado en `SEC-22`.

---

## 4. Hallazgos Críticos (`SEC-01` – `SEC-05`)

### [SEC-01] Ejecución Remota de Comandos y Mutación Total de Estado sin Autenticación sobre WebSocket en Texto Plano
- **Ubicación:** `crates/crisol-remote/src/lib.rs:49-57, 180-199, 204-290, 368-374` y `crates/crisol-remote/src/bin/crisol-remote.rs:7-36`
- **Categoría:** CWE-306 (Missing Authentication), CWE-862 (Missing Authorization), CWE-319 (Cleartext Transmission)
- **Causa raíz:** `RemoteServer` no implementa ningún mecanismo de autenticación (token, secreto de sesión ni TLS). En `handshake()`, si el cliente omite la cabecera HTTP `Origin`, el servidor acepta la conexión incondicionalmente (`lib.rs:368-374`). Acto seguido envía todo el `HostSpec` (`write_spec`, línea `187`) y `handle_message` (`252-266`) despacha `Request::RunCommand` directamente a `CommandHandler` sin lista blanca, sin validar `declared_commands` ni requerir confirmación:
  ```rust
  Request::RunCommand { id: command } => {
      let mut host = host.lock().unwrap_or_else(|error| error.into_inner());
      handler(&mut host, &command);
  ```
  Además, `crisol-remote --addr 0.0.0.0:31337` permite exponer el servidor en interfaces de red externas sobre `ws://` en claro sin advertencia.
- **Impacto:** Cualquier proceso local en hosts compartidos/contenedores o cualquier atacante en red (cuando se enlaza a una interfaz no loopback) puede conectarse sin cabecera `Origin`, leer el estado del `HostSpec`, inyectar parches UI/datasets y ejecutar cualquier `command` ID en el servidor anfitrión.
- **Remediación:** Implementar autenticación por token bearer en tiempo constante durante el upgrade HTTP (exigiendo opt-in explícito para bind sin auth fuera de loopback) y aplicar las mismas políticas `Permissions` de `crisol-agent` sobre `RunCommand` y `ApplyPatch`.

---

### [SEC-02] Double-Free / Use-After-Free por Violación del Contrato Apache Arrow C Data Interface
- **Ubicación:** `crates/crisol-c/src/lib.rs:166-209` (líneas `184-192`), `crates/crisol-c/include/crisol.h:29-35`
- **Categoría:** CWE-415 (Double Free), CWE-416 (Use After Free)
- **Causa raíz:** `crisol_host_set_dataset_arrow` copia bit a bit el `FFI_ArrowArray` mediante `std::ptr::read(array)` sin invalidar la estructura del llamador (`array->release = NULL`):
  ```rust
  let array = unsafe { std::ptr::read(array) };
  let schema = unsafe { &*schema };
  let data = match unsafe { arrow::ffi::from_ffi(array, schema) } { ... };
  ```
  Según el contrato del Arrow C Data Interface, mover un `ArrowArray` exige reemplazar el puntero fuente con `FFI_ArrowArray::empty()` (`release = NULL`). Al usar `std::ptr::read`, tanto el `FFI_ArrowArray` de Rust como el struct del llamador conservan el puntero `release` activo sobre los mismos buffers.
- **Impacto:** Los consumidores en C/C++/PyArrow/DuckDB verifican `if (array.release != NULL) array.release(&array);` al salir de ámbito o cuando la importación retorna `-1`. Si `from_ffi` o `dataset_from_batch` falla, Rust ya liberó `array` al retornar `-1` y el llamador vuelve a liberarlo (Double-Free inmediato). Incluso en éxito (`0`), al caer el dataset en Rust y salir el guard RAII en C, los buffers se liberan dos veces.
- **Remediación:** Validar alineación (`is_aligned()`) y transferir la propiedad atómicamente con `std::ptr::replace(array, FFI_ArrowArray::empty())`.

---

### [SEC-03] Lectura Fuera de Límites en Heap y Pánico FFI vía `PyCapsule` Arrow Desacopladas
- **Ubicación:** `crates/crisol-python/src/lib.rs:387-472` (líneas `396-403, 435-455`)
- **Categoría:** CWE-125 (Out-of-bounds Read), CWE-843 (Type Confusion), CWE-248 (Uncaught Exception/Panic)
- **Causa raíz:** En `arrow_dataset`, la ruta `__arrow_c_array__` obtiene una tupla `(schema_capsule, array_capsule)` desde Python y pasa ambas directamente a `unsafe { arrow::ffi::from_ffi(array, &schema) }`:
  ```rust
  let (array, schema) = unsafe {
      let array_value = std::ptr::read(array);
      let schema_value = std::ptr::read(schema);
      ...
  };
  let data = unsafe { arrow::ffi::from_ffi(array, &schema) }...
  ```
  El Arrow C Data Interface no almacena longitudes de bytes en `FFI_ArrowArray`: `from_ffi` asume que cada buffer tiene al menos `ceil(array.length * schema_type_bits, 8)` bytes. Desde Python puro (sin `ctypes`), un objeto puede devolver la cápsula `"arrow_schema"` de un array `Int64`/`Utf8` junto con la cápsula `"arrow_array"` de un array `Boolean`/`Int8` válido de igual `length`. Además, la ruta `__arrow_c_stream__` (`396-412`) convierte `pointer.as_mut()` sin verificar alineación ni `release.is_some()`, y materializa streams infinitos vía `collect()` + `concat_batches`.
- **Impacto:** Lectura fuera de límites de hasta 64× más allá del buffer del heap (filtrando memoria del proceso en celdas del `Dataset` o desreferenciando bytes arbitrarios como offsets `Utf8`), pánico de Rust por desajuste de `n_buffers` o agotamiento de memoria.
- **Remediación:** Verificar `is_aligned()` y `release.is_some()` antes de importar, limitar filas/bytes totales en `RecordBatchStreamReader`, y no aceptar cápsulas `(schema, array)` desacopladas de fuentes no confiables (priorizar protocolo buffer de Python con `Py_buffer.len` verificado).

---

### [SEC-04] `ComponentRuntime` (Wasmtime) sin Límites de CPU (Fuel/Epoch) ni Memoria/Tablas
- **Ubicación:** `crates/crisol-extensions/src/component.rs:24-100`, `crates/crisol-extensions/Cargo.toml:26`
- **Categoría:** CWE-835 (Infinite Loop), CWE-770 (Allocation of Resources Without Limits)
- **Causa raíz:** A diferencia de `PluginRuntime` (`wasmi`), `ComponentRuntime` instancia componentes WASI Preview 2 con `Engine::default()` y `Store::new(engine, ())` sin configurar `consume_fuel(true)`, interrupción por épocas ni `Store::limiter` (`ResourceLimiter` / `StoreLimitsBuilder`):
  ```rust
  let mut store = Store::new(engine, ());
  let instance = linker.instantiate(&mut store, &component)...
  pub fn engine() -> Engine { Engine::default() }
  ```
- **Impacto:** Cualquier componente WASI Preview 2 no confiable puede ejecutar bucles infinitos en código JIT Cranelift bloqueando el hilo indefinidamente, o instanciar múltiples memorias lineales de 4 GiB / tablas masivas hasta agotar la RAM del host.
- **Remediación:** Configurar `wasmtime::Config` con `consume_fuel(true)` y `max_wasm_stack`, adjuntar `StoreLimitsBuilder` (p. ej. `64 MiB` de memoria, 1 memoria, 1 instancia) mediante `store.limiter(...)`, y recargar fuel acotado antes de `instantiate`, `init` y `on_command`.

---

### [SEC-05] Path Traversal y Lectura Arbitraria de Archivos en `read_zarr` vía `dimension_separator`
- **Ubicación:** `crates/crisol-core/src/data/scientific.rs:129-165, 202-210`
- **Categoría:** CWE-22 (Path Traversal), CWE-73 (External Control of File Name), CWE-770 (Unbounded Allocation)
- **Causa raíz:** `read_zarr` extrae `"dimension_separator"` del JSON `.zarray` como cadena arbitraria sin validar que sea `"."` o `"/"` (únicos valores válidos en Zarr v2) y la interpola en el nombre de chunk pasado a `path.join(key)` y `std::fs::read`:
  ```rust
  let separator = value.get("dimension_separator").and_then(Value::as_str).unwrap_or(".");
  ...
  let key = if shape.len() == 1 { chunk_x.to_string() } else { format!("{chunk_y}{separator}{chunk_x}") };
  let Some(bytes) = read_chunk(&path.join(key)) else { ... };
  ```
  Además, `read_text` y `read_chunk` usan `std::fs::read_to_string` y `std::fs::read` sin cota de tamaño ni chequeo `is_file()`.
- **Impacto:** Un `.zarray` manipulado (p. ej. `"dimension_separator": "/../../../../ruta/archivo_"`) escapa del directorio Zarr y lee archivos del sistema en columnas numéricas o bloquea/agota memoria leyendo archivos especiales o enormes.
- **Remediación:** Restringir `separator` estrictamente a `"." | "/"`, verificar que las rutas resueltas permanezcan dentro de la raíz Zarr sin seguir symlinks externos, y reemplazar `std::fs::read*` por lecturas acotadas (`read_limited`).

---

## 5. Hallazgos de Severidad Alta (`SEC-06` – `SEC-24`)

### [SEC-06] Inyección de Comandos Shell y Acciones Mutables en Workflows de CI/CD
- **Ubicación:** `.github/workflows/platform-pixels.yml:46, 75, 110, 144, 269` y `.github/workflows/release.yml:94, 115, 166, 238, 286, 315, 428` / `release-core.yml:48, 89`
- **Categoría:** CWE-78 (OS Command Injection), CWE-829 (Inclusion of Functionality from Untrusted Control Sphere)
- **Causa raíz:** En `platform-pixels.yml`, la entrada libre `inputs.theme` (`type: string`) se interpola directamente dentro de bloques `run:` (`--theme "${{ inputs.theme }}"`) tanto en runners alojados como en 13 runners **`self-hosted`** persistentes. Adicionalmente, `release.yml`, `release-core.yml`, `ci.yml` y `docs.yml` fijan acciones externas a referencias mutables (`dtolnay/rust-toolchain@master`, `Swatinem/rust-cache@v2`, `pypa/gh-action-pypi-publish@release/v1`) en jobs con acceso a `CARGO_REGISTRY_TOKEN`, `PYPI_API_TOKEN` y `NPM_TOKEN`.
- **Impacto:** Un usuario con permiso para disparar `workflow_dispatch` en `platform-pixels.yml` puede ejecutar comandos arbitrarios en runners `self-hosted` mediante metacaracteres en `theme`; el compromiso de un tag/rama upstream afectaría directamente los secretos de publicación en crates.io, PyPI y npm.
- **Remediación:** Pasar `${{ inputs.theme }}` a través de una variable `env: THEME: ${{ inputs.theme }}` citada (`"$THEME"`) o validarla con regex estricta, y fijar todas las GitHub Actions a su SHA de commit completo (40 hex).

### [SEC-07] Evasión de Autorización de Comandos y Suplantación UI vía `apply_patch` en `crisol-agent`
- **Ubicación:** `crates/crisol-agent/src/mcp.rs:249-257, 297-341` y `crates/crisol-core/src/spec/patch.rs:96-115`
- **Categoría:** CWE-285 (Improper Authorization), CWE-863 (Incorrect Authorization)
- **Causa raíz:** `McpServer::tool("apply_patch")` solo comprueba `!read_only` y permite parches sobre todo el `HostSpec` (incluido `path: ""`, `/commands`, `/menus`, `/widgets`). A su vez, `require_command` (`mcp.rs:336`) llama a `declared_commands()`, que lee dinámicamente `self.host.spec()` cuando no hay `allowed_commands`.
- **Impacto:** En modo `read_write` sin `--allow`, un agente MCP puede parchear `/commands` para añadir un ID interno no declarado e invocarlo de inmediato con `run_command`. Incluso con `allowed_commands` configurado, el agente puede reescribir el `id` de un botón visible `"Guardar"` a `"delete_all"` para que el usuario humano ejecute el comando prohibido al hacer clic (ataque confused-deputy).
- **Remediación:** Capturar `declared_commands` de forma inmutable al inicializar `McpServer` y restringir qué rutas JSON Pointer puede mutar `apply_patch` (bloqueando `/commands`, `/menus`, `id` de botones/diálogos, `Custom` widgets y la raíz `""`).

### [SEC-08] Evasión de Firma Digital, Escape por Symlinks y Ataque de Downgrade en `crisol-extensions`
- **Ubicación:** `crates/crisol-extensions/src/runtime.rs:108-143, 411-433` y `crates/crisol-extensions/src/registry.rs:50-94`
- **Categoría:** CWE-347 (Improper Verification of Cryptographic Signature), CWE-494, CWE-59
- **Causa raíz:** En `module_bytes()` (`runtime.rs:423-431`), la verificación de firma solo se ejecuta `if manifest.signature.is_some()`. Si el atacante omite `"signature"` y `"checksum"` de `extension.json`, `self.verifier` nunca es invocado. Además, `module_bytes()` lee directamente `manifest.module_path(directory)` siguiendo symlinks externos, `SignatureVerifier` no cubre metadatos del manifiesto (como `capabilities`), y `ExtensionRegistry::updates()` (`registry.rs:50-55`) compara `version != &entry.version` aceptando URLs `http://` e ignorando `entry.signature`.
- **Impacto:** Carga de extensiones arbitrarias sin firma aunque `with_signature_verifier` esté configurado, lectura de archivos fuera del paquete por symlink y downgrade silencioso a versiones vulnerables desde el registro.
- **Remediación:** Exigir `manifest.signature.is_some()` siempre que `self.verifier.is_some()`, firmar canónicamente `(id, version, api, capabilities, sha256_wasm)`, rechazar symlinks fuera del directorio de la extensión y comparar versiones semánticas (`>`) sobre `https://` en `ExtensionRegistry`.

### [SEC-09] OOM de hasta 64 GiB en el Host desde el Sandbox WASM vía `host_log`
- **Ubicación:** `crates/crisol-extensions/src/runtime/host_api.rs:19-100, 215-227` y `crates/crisol-extensions/src/runtime.rs:348-349, 396-397`
- **Categoría:** CWE-770 (Uncontrolled Resource Allocation), CWE-789
- **Causa raíz:** `read_string` permite leer slices de hasta toda la memoria lineal (`MEMORY_LIMIT = 64 MiB`). `MAX_LOGS = 1024` y `MAX_CONTRIBUTIONS = 1024` solo limitan el número de entradas, no los bytes totales, y las llamadas importadas no descuentan fuel proporcional a la longitud. `ExtensionManager` además acumula `logs` y `denied` indefinidamente sin límite ni método de drenado.
- **Impacto:** Un plugin con **cero capacidades** puede crecer su memoria a 64 MiB (bytes `\0` válidos en UTF-8) e invocar `host_log(0, 64 MiB)` 1.024 veces consumiendo mínimo fuel y forzando 64 GiB de asignación en el heap del host.
- **Remediación:** Imponer límites estrictos por string en `read_string` (p. ej. `4 KiB` para logs, `16 KiB` para JSON), descontar fuel por byte copiado, y acotar `ExtensionManager.logs`/`denied` con un buffer circular.

### [SEC-10] Lectura de 2 GiB Pre-Chequeo, Oráculo de Existencia y TOCTOU en `workbench.host_read_file`
- **Ubicación:** `crates/crisol-extensions/src/runtime/host_api.rs:104-162`
- **Categoría:** CWE-203 (Observable Discrepancy), CWE-367 (TOCTOU Race Condition), CWE-789
- **Causa raíz:** (1) `std::fs::canonicalize(&path)` se ejecuta antes de comprobar si `granted` tiene alguna capacidad `FilesystemRead`, devolviendo `-3` si la ruta existe y `-4` si no existe. (2) `out_ptr` y `out_cap` no se validan contra `memory.data_size(&caller)` antes de `File::open` y `read_to_end`, permitiendo que `out_cap = i32::MAX` lea 2 GiB en RAM del host antes de fallar `memory.write` (`-6`). (3) Tres llamadas separadas (`canonicalize`, `metadata`, `File::open`) dejan ventana TOCTOU para symlinks o FIFOs bloqueantes. (4) Los prefijos relativos se resuelven contra `current_dir()`.
- **Impacto:** Enumeración completa de archivos del host por plugins sin permisos, picos de 2 GiB de RAM/disco y bloqueo o escape de directorio por carrera de symlinks.
- **Remediación:** Retornar `-3` inmediatamente si `granted.is_empty()`, validar `out_ptr >= 0`, `out_cap >= 0` y límites de memoria WASM antes de abrir el archivo, anclar prefijos a una raíz explícita y usar descriptores seguros (`cap-std` / `O_NOFOLLOW` + `O_NONBLOCK` + `file.metadata()`).

### [SEC-11] Sobrescritura de Memoria del Guest en Offset `1024` (`__data_base`) y UB por Puntero Nulo en `alloc`
- **Ubicación:** `crates/crisol-extensions/src/runtime.rs:324-345`, `crates/crisol-extension-sdk/src/lib.rs:33-36`
- **Categoría:** CWE-787 (Out-of-bounds Write), CWE-476 (NULL Pointer Dereference)
- **Causa raíz:** Cuando una extensión no exporta `alloc`, `ExtensionManager::invoke` escribe el comando en el offset fijo `1024usize`, que coincide con `__data_base` (`.rodata`/`.data` en `wasm-ld`). Además, si `alloc` falla y retorna `0` (`NULL`), `usize::try_from(0)` es aceptado, escribiendo en la dirección `0` y haciendo que `crisol_extension_sdk::read_command` ejecute `std::slice::from_raw_parts(0 as *const u8, length)`, lo cual es UB inmediato en Rust.
- **Impacto:** Corrupción silenciosa de variables globales/constantes del plugin o comportamiento indefinido en guests Rust.
- **Remediación:** Exigir el export `alloc`, rechazar `pointer <= 0` en el host y comprobar `pointer != 0` / `length == 0` en `read_command`.

### [SEC-12] Pánico No Capturado a través de la Frontera `extern "C"` Durante Acceso o Teardown de TLS
- **Ubicación:** `crates/crisol-c/src/lib.rs:29-35, 54-62, 408-410`
- **Categoría:** CWE-248 (Uncaught Exception), CWE-755
- **Causa raíz:** `crisol_last_error()` no está envuelta en `guarded` (`catch_unwind`) y llama directamente a `LAST_ERROR.with(|slot| slot.borrow().as_ptr())`. Igualmente `guarded` llama a `set_error()` *fuera* de `catch_unwind`. Si un destructor de hilo en C/C++/Go/Python invoca `crisol_host_free`, `crisol_string_free` o `crisol_last_error` tras destruirse el TLS de Rust, `LocalKey::with` entra en pánico y aborta el proceso por tratarse de `extern "C"`.
- **Impacto:** Aborto (`SIGABRT`) del proceso anfitrión durante la finalización de hilos.
- **Remediación:** Usar `LAST_ERROR.try_with` y `try_borrow` / `try_borrow_mut` en `set_error` y `crisol_last_error`, devolviendo `c"".as_ptr()` como respaldo seguro.

### [SEC-13] Inyección de Código Python y Rust en Exportadores de `CommandJournal`
- **Ubicación:** `crates/crisol-core/src/state/journal.rs:88-112`, `crates/crisol-core/src/commands/command.rs:80-84`
- **Categoría:** CWE-94 (Improper Control of Generation of Code)
- **Causa raíz:** `CommandId` deriva `Deserialize` sin validar `CommandId::is_valid()`. `export_python()` solo escapa `\` y `"` en `id` (permitiendo `\n`, `\r`, `\0` e interpolando `args` JSON crudo), y `export_rust()` interpola `entry.command.as_str()` sin escape alguno dentro de `"..."`.
- **Impacto:** Exportar a script Python o Rust un `journal.json` manipulado inyecta sentencias arbitrarias que se ejecutan al correr o compilar el replay.
- **Remediación:** Validar `CommandId::is_valid()` al deserializar y exportar; serializar literales con `serde_json::to_string` / `{:?}` y pasar `args` en Python vía `json.loads(...)`.

### [SEC-14] Preasignación sin Cota de 4 GiB desde Prefijo `uint32` en `clients/go`
- **Ubicación:** `clients/go/main.go:42-54`
- **Categoría:** CWE-770, CWE-789
- **Causa raíz:** `readFrame` lee 4 bytes big-endian de `stdout` y ejecuta inmediatamente `payload := make([]byte, binary.BigEndian.Uint32(length[:]))` sin validar un límite máximo ni comprobar disponibilidad de bytes.
- **Impacto:** Un error/panic ASCII en `stdout` del subproceso (p. ej. `"Erro"` = 1,16 GiB) o un sidecar malicioso dispara una reserva de hasta 4 GiB y colapso OOM en Go.
- **Remediación:** Verificar `length <= maxFrameBytes` (p. ej. `16 MiB` o `64 MiB`) antes de asignar memoria.

### [SEC-15] Lectura `stdin.lock().lines()` sin Límite de Tamaño en `McpServer::serve_stdio`
- **Ubicación:** `crates/crisol-agent/src/mcp.rs:168-191` (`171-172`)
- **Categoría:** CWE-770, CWE-400
- **Causa raíz:** `serve_stdio` usa `stdin.lock().lines()`, acumulando bytes indefinidamente en heap hasta encontrar `\n` o EOF.
- **Impacto:** Un cliente MCP que envíe un flujo continuo sin salto de línea agota la memoria RAM de `crisol-mcp`.
- **Remediación:** Leer con `take(MAX_MCP_LINE_BYTES + 1)` y descartar líneas sobredimensionadas devolviendo error JSON-RPC `-32600`.

### [SEC-16] Agotamiento Permanente de Conexiones y Fijación de ~2 GiB RAM en `crisol-remote`
- **Ubicación:** `crates/crisol-remote/src/lib.rs:31, 38-42, 103-119, 173-179, 440-444`
- **Categoría:** CWE-400, CWE-770
- **Causa raíz:** Tras `handshake()`, `serve_connection` ejecuta `writer.set_read_timeout(None)` (`línea 178`). No existen heartbeats `Ping` ni timeouts de inactividad, y `read_websocket` bloquea en `take(length).read_to_end(&mut payload)` indefinidamente. Además, `HANDSHAKE_TIMEOUT` (10s) aplica por `read()` individual, no como deadline total del handshake.
- **Impacto:** 32 conexiones inactivas (`MAX_CONNECTIONS`) bloquean permanentemente el servidor (`503`), y anunciando frames de 64 MiB sin enviar el último byte retienen ~2 GiB de RAM indefinidamente.
- **Remediación:** Mantener timeouts finitos de lectura con heartbeats `Ping`/`Pong` periódicos e imponer un deadline `Instant` global por handshake y por frame.

### [SEC-17] Crecimiento Ilimitado de `Host.datasets` vía `SetData` / `Message::Data`
- **Ubicación:** `crates/crisol-remote/src/lib.rs:267-274`, `crates/crisol-host/src/runtime/messages.rs:39-42, 67-73`, `crates/crisol-host/src/runtime.rs:346-349`
- **Categoría:** CWE-770, CWE-400
- **Causa raíz:** `Host::set_dataset` inserta en `BTreeMap<String, Arc<Dataset>>` sin límite de cantidad de datasets ni presupuesto total de memoria, y no existe operación de borrado.
- **Impacto:** Múltiples `SetData` con distintos nombres agotan progresivamente la memoria del servidor `crisol-remote` o `crisol --stdio`.
- **Remediación:** Establecer un límite máximo de datasets y un presupuesto global de bytes/celdas en `Host`.

### [SEC-18] Asignación Multi-GB sin Cota en `render_plot`/PNG y Overflow `u32` en `draw_text`
- **Ubicación:** `crates/crisol-plot-core/src/spec.rs:148-169`, `crates/crisol-plot-render/src/png.rs:12-14, 184-195, 214-216`, `crates/crisol-python/src/lib.rs:477-492`, `crates/crisol-headless/src/lib.rs:105-110`
- **Categoría:** CWE-789, CWE-190
- **Causa raíz:** `PlotSpec::validate()` solo exige `width > 0 && height > 0` sin límite superior (y `crisol-headless` convierte `*width as u32` sin cota). `png::render` asigna `Pixmap::new` (`4 * W * H`) más copia en `png::encode`, todo ello manteniendo el GIL en `crisol-python::render_plot`. Además, en `draw_text` (`png.rs:191`), `((py as u32 * pixmap.width() + px as u32) * 4)` desborda `u32` cuando `width * height >= 2^30`.
- **Impacto:** Un JSON `PlotSpec` pequeño con dimensiones grandes asigna múltiples GiB bloqueando todos los hilos de Python bajo el GIL o provoca pánico/corrupción de índice en `draw_text`.
- **Remediación:** Limitar `width`, `height` (p. ej. `<= 16_384`), área total (`<= 64M` píxeles) y puntos en `PlotSpec::validate()`, liberar el GIL con `py.detach`, y usar aritmética `usize` en `draw_text`.

### [SEC-19] Bombas ZIP en `.xlsx`/`.ods` y Explosión de Memoria por Hojas Dispersas
- **Ubicación:** `crates/crisol-viewer/src/viewer/excel.rs:11-36` y `crates/crisol-core/src/data/workbook.rs:35-60, 112-145`
- **Categoría:** CWE-409 (Improper Handling of Highly Compressed Data), CWE-770
- **Causa raíz:** `excel.rs` materializa todas las hojas como `Vec<Vec<Cell>>` densos sin cota de filas, columnas o celdas (una hoja de 2 KB con datos en `A1` y `XFD1048576` genera `17,18 × 10⁹` celdas ≈ 550 GB). Ninguno de los dos crates limita el ratio o tamaño descomprimido del flujo ZIP en `calamine`; `workbook.rs` aplica `MAX_CELLS = 50_000_000` *por hoja* (no global) y clona cadenas compartidas por cada celda.
- **Impacto:** Archivos `.xlsx`/`.ods` minúsculos provocan OOM inmediato al abrirse.
- **Remediación:** Prevalidar tamaños descomprimidos ZIP, limitar celdas totales globales (p. ej. `<= 5_000_000`) y bytes de cadenas, y cargar hojas bajo demanda.

### [SEC-20] Desbordamientos de Pila (`SIGSEGV`) por Recursión sin Cota en Parsers y Árboles
- **Ubicación:** `crates/crisol-core/src/data/query/parser.rs:253-277, 367-386`, `src/commands/when.rs:234-258`, `src/spec/patch.rs:110-140`, `crates/crisol-plot-core/src/math_text.rs:15-131`, `crates/crisol-chem2d/src/rings.rs:173-197`, `src/layout.rs:215-220`, `src/smiles.rs:420-483`, `crates/crisol-host/src/runtime.rs:119-153, 272-287`
- **Categoría:** CWE-674 (Uncontrolled Recursion)
- **Causa raíz:**
  - `Query::parse` en `Token::LBracket` (`367-386`) recursiona a `primary()?` sin llamar `self.enter()?`, evadiendo `MAX_DEPTH = 64`; además `or`/`and` en `Query` y `When` forman árboles `Box` lineales de profundidad `N` que desbordan la pila en `Drop`/evaluación.
  - `math_text::to_unicode_math` recursiona por cada `{...}` anidado sin límite de profundidad (y con copia $O(N^2)$).
  - `rings::component_count`, `layout::ring_systems` (Union-Find `find` recursivo) y `smiles::write_component` (DFS recursivo) desbordan la pila con cadenas moleculares de ~30.000 átomos.
  - `Patch::apply` permite anidar punteros JSON (`/children/0/...`) más allá de 128 niveles y `Host::new`/`set_spec` no comprueban `MAX_SPEC_DEPTH`.
- **Impacto:** Aborto instantáneo del proceso por `SIGSEGV` (no capturable con `catch_unwind`).
- **Remediación:** Aplicar `enter()?` en `[` y aplanar `And`/`Or` con `Drop` iterativo; limitar profundidad en `to_unicode_math`, `Patch::apply` y `Host::with_actions`/`set_spec`; convertir `find` y `write_component` a bucles iterativos y acotar átomos en parsers 2D.

### [SEC-21] Evasión de Invariantes en `serde::Deserialize` (Ciclos, Panics OOB y Bombas de Memoria)
- **Ubicación:** `crates/crisol-core/src/state/history.rs:128-354`, `src/app/history_panel.rs:62-70`, `crates/crisol-viewer/src/viewer/text.rs:8-14, 70-76`, `src/viewer/table.rs:91-97, 146-152`, `crates/crisol-core/src/data/dataset.rs:11-23`, `crates/crisol-plot-core/src/filter.rs:55-72, 164-206`, `src/analysis.rs:95-115, 308, 421`, `crates/crisol-chem2d/src/rings.rs:71-83`
- **Categoría:** CWE-502 (Deserialization of Untrusted Data), CWE-129, CWE-835, CWE-789
- **Causa raíz:** Múltiples tipos derivan `Deserialize` directo sobre campos internos sin validar invariantes:
  - `History<S>`: índices fuera de rango (`nodes[current.0]`) provocan pánico y punteros `parent` cíclicos causan bucles infinitos en `History::path()` y `history_panel::depth_of()`.
  - `TextFile.starts` y `Table.columns`: provocan pánicos de corte UTF-8 o OOB en `show()`.
  - `Dataset.len`: un JSON de 30 bytes con `"len": 10000000000` provoca reservas multi-GB.
  - `FilterSettings`: `gaussian_sigma = 1e9` reserva 48 GB; `savgol_order = 50_000` reserva 20 GB ($O(\text{order}^3)$); `spectrogram` `window` grande desborda `next_power_of_two()`.
  - `rings::cycle_basis`: dimensiona bitvectors por `BondId.slot() as usize + 1`; un `BondId.slot = u32::MAX` reserva 536 MB por anillo candidato (5,37 GB con 10 anillos).
- **Remediación:** Usar `#[serde(try_from = "...")]` validando aciclicidad e índices en `History`, recomputando metadatos en `TextFile`/`Table`/`Dataset`, acotando parámetros de `FilterSettings`, e indexando `cycle_basis` densamente sobre `0..bonds.len()`.

### [SEC-22] Overflow `i64` (`2^64` Iteraciones) en `axis.rs` y Bucles Infinitos por Estancamiento IEEE-754
- **Ubicación:** `crates/crisol-plot-core/src/axis.rs:106-110, 142-155, 243-279, 297-300`, `crates/crisol-chem2d/src/paint.rs:193-240`, `crates/crisol-plot/src/plot/scene.rs:209-242`, `crates/crisol-mol3d/src/crystal.rs:215-235`, `src/camera.rs:111-121`, `src/view/paint.rs:310-320`
- **Categoría:** CWE-190 (Integer Overflow), CWE-835 (Infinite Loop)
- **Causa raíz:**
  - En `axis.rs`, si `min = -1e308, max = 1e308` (`max - min = inf`), `nice_step` devuelve `1.0`. Luego `first` satura a `i64::MIN` y `last` a `i64::MAX`. En release, `last - first` envuelve a `-1` (`<= 1000`), entrando en `for index in i64::MIN..=i64::MAX` (`2^64` iteraciones hasta OOM). En debug entra en pánico (igual `first - 1` en línea `273`).
  - `paint_grid` (`chem2d/paint.rs`), `marching_line` (`plot/scene.rs`) y `pore_points` (`mol3d/crystal.rs`) acumulan flotantes (`x += step`, `left -= step`) sobre coordenadas grandes (`±1e17` o `1e10_f32`) donde el incremento es menor al ULP, estancando el bucle en infinito hasta OOM. En `mol3d/view/paint.rs:313`, coordenadas `> f32::MAX` proyectan a `inf` generando `segments = usize::MAX`.
- **Impacto:** Cuelgue total de la UI y OOM en gráficos 2D/3D y editor químico.
- **Remediación:** Validar `(max - min).is_finite()` y usar `checked_sub` en `axis.rs`; iterar con índices enteros y recortar segmentos al viewport antes de trazar líneas discontinuas.

### [SEC-23] Amplificación $O(M^2)$ en `parse_cif`, Colisión Espacial $\binom{N}{2}$ y DFS Exponencial en `crisol-mol3d`
- **Ubicación:** `crates/crisol-mol3d/src/cif.rs:15-53, 145, 176-218`, `src/scene.rs:252-322`, `src/biomol.rs:231-280, 384-477`
- **Categoría:** CWE-407 (Algorithmic Complexity), CWE-789, CWE-190
- **Causa raíz:** `parse_cif` multiplica `rows * operations` sin límite y escanea `scene.atoms` linealmente ($O(M^2)$) para deduplicar. `infer_bonds` y `detect_interactions` agrupan en celdas de `3.2 Å` / `6.0 Å` sin tope de átomos por celda ni grado máximo (50.000 átomos cerca del origen generan hasta 1.250 millones de enlaces ≈ 30 GB), y suman `cx + dx` sin `checked_add` sobre coordenadas `>= 1e20` (pánico en debug). Luego `biomol::collect_rings` ejecuta DFS de ciclos sin límite de grado.
- **Impacto:** Un `.cif` o `.xyz`/`.pdb` pequeño congela o colapsa la aplicación por OOM/pánico.
- **Remediación:** Limitar operadores de simetría y átomos totales en CIF, usar hash espacial en deduplicación, verificar `.is_finite()` y rangos en coordenadas 3D, usar `checked_add` en celdas, y acotar grado máximo y enlaces/anillos totales.

### [SEC-24] Fuga de VRAM a 60 Hz, Colisión de IDs y Pánicos `wgpu` en Renderizado GPU
- **Ubicación:** `crates/crisol-plot/src/plot/gpu.rs:102-135, 273, 348`, `src/plot/mod.rs:362-366`, `crates/crisol-mol3d/src/gpu/pick.rs:29-53, 141`, `pipelines.rs:19-65`
- **Categoría:** CWE-772 (Missing Release of Resource), CWE-400
- **Causa raíz:** `GpuResources.lines` clavea buffers con las coordenadas `f32` de `frame.left()/top()` sin evicción; al hacer scroll o redimensionar se filtran `wgpu::Buffer` en VRAM a 60 Hz, y líneas/triángulos comparten el mismo `id` sobrescribiéndose mutuamente. En `crisol-mol3d`, `read_pick` omite comprobar `max_texture_dimension_2d` (pánico de validación `wgpu` en ventanas HiDPI grandes) y bloquea con `PollType::wait_indefinitely()`; tampoco se verifica `max_buffer_size`.
- **Impacto:** Agotamiento de memoria de GPU, corrupción visual y pánicos fatales del driver gráfico.
- **Remediación:** Clavear por `(plot_id, layer_kind)` con recolección de entradas inactivas por frame, validar `device.limits()` antes de crear texturas/buffers y usar `PollType::Wait` con timeout.

---

## 6. Hallazgos de Severidad Media (`SEC-25` – `SEC-45`)

### [SEC-25] Token de confirmación rejugable, botones destructivos omitidos y comandos deshabilitados ejecutables
- **Ubicación:** `crates/crisol-agent/src/mcp.rs:258-317`, `crates/crisol-agent/src/bin/crisol-mcp.rs:50-62`, `crates/crisol-core/src/agent/permissions.rs:54-77`
- **CWE:** CWE-294, CWE-863
- **Causa raíz:** `confirmation_token` es un secreto estático compartido por todos los `sensitive_commands`; no se consume ni se liga al `id` del comando. `crisol-mcp` solo marca como sensibles los comandos con `category == "destructive"` de `spec.commands`, pero `declared_commands()` también habilita botones (incluso `variant: "destructive"`), sin confirmación. `run_command` ignora `CommandSpec.enabled`, `when` y `Button { enabled: false }`. `Permissions::confirm` reemplaza `sensitive_commands` en vez de extenderlo.
- **Impacto:** Una vez que el token aparece en el contexto del agente, puede reutilizarse para cualquier comando sensible; comandos deshabilitados o destructivos pueden ejecutarse sin confirmación.
- **Remediación:** Confirmación de un solo uso ligada a `(secuencia, command_id)`, incluir botones destructivos en el conjunto sensible, exigir `enabled == true`, y hacer que `confirm()` extienda el conjunto.

### [SEC-26] Fuga de longitud del secreto por tiempo en `constant_time_eq`
- **Ubicación:** `crates/crisol-agent/src/mcp.rs:365-373`
- **CWE:** CWE-208
- **Causa raíz:** el bucle itera `0..left.len().max(right.len())`; el tiempo crece solo cuando la entrada supera al secreto, revelando su longitud.
- **Impacto:** un cliente con medición de tiempo puede inferir la longitud del token; entradas enormes amplifican CPU.
- **Remediación:** comparar digests SHA-256 de longitud fija o usar `subtle::ConstantTimeEq` limitando antes la longitud de entrada.

### [SEC-27] Handshake HTTP/WebSocket incompleto
- **Ubicación:** `crates/crisol-remote/src/lib.rs:74-82, 318-386`, `src/bin/crisol-remote.rs:7-36`
- **CWE:** CWE-346, CWE-350, CWE-436
- **Causa raíz:** la línea de petición se omite sin validar (`lines == 1 → continue`); no se verifican `Upgrade`, `Connection`, `Sec-WebSocket-Version` ni `Host`; un `Origin` duplicado sobrescribe al anterior; `allow_origin("null")` se acepta; el binario no ofrece `--allow-origin`.
- **Impacto:** DNS rebinding, secuestro de WebSocket entre sitios y confusión de proxies inversos.
- **Remediación:** validar método, ruta y cabeceras obligatorias, rechazar cabeceras duplicadas, validar `Host`, rechazar `"null"` salvo opt-in explícito y añadir `--allow-origin`.

### [SEC-28] Resolución relativa al CWD y ejecución de `CRISOL_SIDECAR` en el cliente Go
- **Ubicación:** `clients/go/main.go:57-65, 84-97`
- **CWE:** CWE-426, CWE-78, CWE-200
- **Causa raíz:** `root` se calcula como `../..` respecto al directorio de trabajo; `CRISOL_SIDECAR` reemplaza el ejecutable sin validación y `exec.Command` hereda todo el entorno.
- **Impacto:** ejecución de un binario plantado según el directorio de trabajo o `PATH`, y exposición de variables de entorno sensibles al proceso hijo.
- **Remediación:** anclar rutas con `os.Executable`/`runtime.Caller`, exigir ruta absoluta validada y pasar un `Env` mínimo.

### [SEC-29] Crecimiento ilimitado del spec, clonado cuadrático y bloqueo de protocolo > 64 MiB
- **Ubicación:** `crates/crisol-host/src/runtime.rs:230-270`, `crates/crisol-core/src/protocol/mod.rs:218, 229-261`
- **CWE:** CWE-400, CWE-770
- **Causa raíz:** `Host::apply` limita la profundidad pero no bytes, nodos ni longitud de arrays; clona el JSON completo dos veces por parche ($O(N^2)$). `write_frame` admite hasta `u32::MAX` mientras `read_frame` rechaza más de 64 MiB.
- **Impacto:** agotamiento de CPU/memoria y sesiones inutilizables cuando el spec serializado supera 64 MiB.
- **Remediación:** `MAX_SPEC_NODES`/`MAX_SPEC_BYTES` por debajo de `MAX_FRAME_BYTES` y aplicar el mismo límite en `write_frame`.

### [SEC-30] `NativeWorkbench::apply_patch` evade validaciones y desincroniza estado
- **Ubicación:** `crates/crisol-python/src/lib.rs:63-83`
- **CWE:** CWE-20, CWE-674
- **Causa raíz:** parchea y guarda `spec_json` antes de `host.apply`, sin comprobar `MAX_SPEC_DEPTH` ni `SPEC_VERSION`; si `host.apply` falla, `spec_json` queda modificado y desfasado.
- **Impacto:** objeto inutilizable (`recursion limit exceeded` permanente) o estado inconsistente.
- **Remediación:** validar mediante `Host` y confirmar `spec_json` solo tras el éxito.

### [SEC-31] Congelamiento del hilo UI por reentrancia en `drain_posts` y `step`
- **Ubicación:** `crates/crisol-python/src/lib.rs:198-218, 256-269`
- **CWE:** CWE-835, CWE-400
- **Causa raíz:** `drain_posts` vacía la cola en un `loop` hasta que esté vacía, de modo que un callback que se reprograma con `post()` nunca termina; `step(frames)` no tiene tope ni llama a `py.check_signals()`.
- **Impacto:** UI colgada y `step()` no interrumpible con Ctrl+C.
- **Remediación:** drenar solo una instantánea por frame, acotar la cola y comprobar señales en cada iteración.

### [SEC-32] Lecturas de archivo sin límite y carrera en `reload_if_changed`
- **Ubicación:** `crates/crisol-host/src/runtime.rs:160-168, 289-326`, `crates/crisol-core/src/storage.rs:130-132`, `state/session.rs:299`, `state/recovery.rs:132`, `state/journal.rs:219`, `state/notebook.rs:107`, `state/project.rs:169`, `extensions/mod.rs:215`, `locale.rs:78`
- **CWE:** CWE-400, CWE-367
- **Causa raíz:** `read_to_string` sin tope ni `is_file()`; `reload_if_changed` actualiza `modified` antes de que `load` tenga éxito y consulta metadatos en cada frame.
- **Impacto:** OOM o bloqueo con FIFOs/`/dev/zero`/archivos enormes (reteniendo el `Mutex<Host>` en `crisol-remote`); recargas perdidas en escrituras no atómicas.
- **Remediación:** helper común acotado con `take(MAX + 1)`, verificar `is_file()` y actualizar `modified` solo tras parsear.

### [SEC-33] Permisos `0o644`/`0o755` en datos de sesión
- **Ubicación:** `crates/crisol-core/src/storage.rs:88-117, 228-230`
- **CWE:** CWE-732, CWE-276
- **Causa raíz:** directorios con `create_dir_all` y temporales con `create_new` usan permisos por defecto; `rename` reemplaza el inodo y revierte cualquier `chmod 0600` previo; el fallback deja el temporal si falla.
- **Impacto:** búferos sin guardar, journal y rutas de trabajo legibles por otros usuarios locales.
- **Remediación:** en Unix, `0o700` para directorios y `0o600` para archivos; limpiar el temporal en el fallback.

### [SEC-34] División por cero y overflow en Zarr
- **Ubicación:** `crates/crisol-core/src/data/scientific.rs:106-120, 149-156, 218-222`
- **CWE:** CWE-369, CWE-190, CWE-789
- **Causa raíz:** `chunks: [0]` produce `div_ceil(0)`; `shape.iter().product::<u64>()` sin `checked_mul` ni tope; `filter_map(as_u64)` descarta silenciosamente elementos inválidos.
- **Impacto:** un `.zarray` de ~100 bytes provoca pánico u OOM.
- **Remediación:** rechazar chunks cero y entradas no `u64`, usar `checked_mul` y limitar elementos totales.

### [SEC-35] Pánico por corte UTF-8 en `Theme::from_vscode_json`
- **Ubicación:** `crates/crisol-core/src/theme/studio.rs:179-197`
- **CWE:** CWE-248
- **Causa raíz:** `parse_color` comprueba `text.len()` (bytes) y corta `&text[0..2]`, etc.; un color con carácter no ASCII provoca pánico.
- **Impacto:** caída de la UI al importar un tema manipulado.
- **Remediación:** delegar en `Rgba::from_hex` (usa `get(..)`) y activar `clippy::string_slice`.

### [SEC-36] Capacidades de extensión: prefijos inseguros, UI de permisos rota, hijacking de comandos y ABI `host_log`
- **Ubicación:** `crates/crisol-core/src/extensions/mod.rs:158-167, 177-207, 266-269`, `crates/crisol-extensions/src/ui.rs:78-90`, `src/runtime.rs:286-291`, `src/runtime/host_api.rs:46-60`, `crates/crisol-extension-sdk/src/lib.rs:24-27, 42-57`
- **CWE:** CWE-22, CWE-451, CWE-694, CWE-686
- **Causa raíz:** `Capability::parse` acepta `filesystem:read:/`, `../..`, `.` y caracteres de control/Bidi; `module_path()` no aplica `entry_is_safe`; la UI compara con `.contains` el formato `Debug` contra el formato del manifiesto (falsos positivos entre capacidades); `host_register` acepta cualquier `id` sin espacio de nombres, y `invoke` atiende al primero por orden alfabético; el SDK declara `host_log` con retorno `i32` mientras el host lo registra sin retorno.
- **Impacto:** concesiones de permisos engañosas o excesivas, intercepción de comandos entre extensiones y SDK incapaz de usar `log`.
- **Remediación:** `Capability::as_str()`/`Display` canónico, igualdad exacta, validar prefijos y rechazar caracteres de control/Bidi, prefijar `id` con `manifest.id.` y alinear la firma de `host_log`.

### [SEC-37] Cuelgue de CPU en SQLite y OOM en `hex(blob)`
- **Ubicación:** `crates/crisol-core/src/data/sqlite.rs:109-151, 216-218`
- **CWE:** CWE-400, CWE-770
- **Causa raíz:** el tope `MAX_ROWS` solo se evalúa entre filas; sin `progress_handler` ni `SQLITE_DBCONFIG_DEFENSIVE`; `hex()` reserva un `String` por byte.
- **Impacto:** CTE recursivas o `zeroblob()` bloquean el hilo u agotan memoria.
- **Remediación:** `progress_handler` con deadline/cancelación, presupuesto total de bytes y `String::with_capacity` con `fmt::Write`.

### [SEC-38] Bombas de descompresión y re-parseo por frame en conectores/visor
- **Ubicación:** `crates/crisol-core/src/data/parquet_file.rs:21-37`, `arrow_ipc.rs:24-37`, `csv.rs:130-250`, `crates/crisol-viewer/src/viewer/registry.rs:214-460`, `registry/helpers.rs:42-75`, `crates/crisol-ui-kit/src/foundation/icons.rs:191-224`
- **CWE:** CWE-409, CWE-776, CWE-400
- **Causa raíz:** Parquet/Arrow/CSV se materializan sin tope de filas/bytes/celdas; `ViewerRegistry::show` reparsea CSV/JSON/YAML/TOML/Markdown en cada frame (YAML con alias expande de forma exponencial); `hex()` formatea hasta 512 MiB en un único label; `rasterize` acepta `.svgz` sin límite de descompresión, DTD, nodos ilimitados y `data:` anidados.
- **Impacto:** congelamiento de UI u OOM al abrir archivos pequeños pero maliciosos.
- **Remediación:** cachear el parseo por hash, limitar tamaño/alias/nodos, virtualizar `hex`/`logs`/`tree` y limitar descompresión SVG, DTD y nodos.

### [SEC-39] Overflows aritméticos y de shift en geo, pirámides, consultas y gráficos
- **Ubicación:** `crates/crisol-geo/src/lib.rs:258-271`, `crates/crisol-core/src/data/pyramid.rs:138-225`, `data/query_v2.rs:63-160`, `crates/crisol-plot-core/src/decimate.rs:67-88`, `crates/crisol-plot/src/plot/three/paint.rs:355-362`, `plot/three/series.rs:143-159`, `plot/families.rs:7-55, 153-193`, `src/components/icon_grid.rs:123-263`
- **CWE:** CWE-190, CWE-369, CWE-789
- **Causa raíz:** `1u32 << tile.zoom` y `tile.x + 1` sin comprobar; `block << level` sin `checked_shl`; `index + distance` en `Lead`; `join` sin tope; `one_per_cell` sin validar `cell`/frame (hasta ~1,25 TB); `Surface` reserva `columns * rows`; `hexbin`/`histogram` con `bins` sin tope; `IconGrid` suma `+ 1` sobre `usize` sin saturar.
- **Impacto:** pánicos, datos corruptos en release u OOM.
- **Remediación:** `checked_*`/`saturating_*`, validar entradas finitas y positivas, y limitar dimensiones y bins.

### [SEC-40] Geometría extrema, `NaN` en `clamp()`, `SettingsSchema` invertido y exportaciones corruptas
- **Ubicación:** `crates/crisol-host/src/view.rs:213-439`, `runtime.rs:408-413`, `runtime/native.rs:49-52`, `crates/crisol-plot/src/plot/config.rs:285-336`, `plot/three/config.rs:199-251`, `plot/annotations.rs:237-251`, `crates/crisol-ui-kit/src/components/settings_schema.rs:143-218`, `components/data_grid.rs:47-49`, `crates/crisol-plot-render/src/layout.rs:246`, `pdf.rs:55-141`, `svg.rs:135-141`, `crates/crisol-chem2d/src/molfile.rs:267-270`, `cdxml.rs:60-68`
- **CWE:** CWE-20, CWE-116, CWE-682
- **Causa raíz:** `HostSpec` acepta tamaños de ventana, fuentes, sliders y gaps arbitrarios; `f32::NAN.clamp(..)` devuelve `NaN` y llega a `FontId::proportional`; `SettingsSchema` toma `minimum=200` con `maximum=100` por defecto; los exportadores escriben `NaN`/`inf` en PDF/SVG y no eliminan caracteres de control prohibidos en XML 1.0; `PlotAnnotation::Ellipse` sombrea `center` (datos → píxeles) y luego pasa píxeles + radios de datos a `to_screen`.
- **Impacto:** pánicos de renderizado, geometría inutilizable y archivos PDF/SVG/PNG inválidos.
- **Remediación:** validar y acotar todos los campos numéricos, usar un `finite_clamp`, normalizar `min/max`, filtrar caracteres XML ilegales, dividir polilíneas en puntos no finitos y corregir `Ellipse`.

### [SEC-41] Pánico por `charge = -128` y complejidad cuadrática en parsers químicos 2D
- **Ubicación:** `crates/crisol-chem2d/src/smiles.rs:451-455`, `crates/crisol-chem-core/src/model.rs:135-158`, `crates/crisol-chem2d/src/molfile.rs:52-55, 217-220`, `cdxml.rs:22-25`, `layout.rs:678-845`
- **CWE:** CWE-190, CWE-407
- **Causa raíz:** `-entry.charge` con `i8::MIN` desborda; `add_bond` recorre átomos y enlaces en cada inserción; los exportadores usan `position(..)` por enlace; `next_direction`/`relocate_leaves` son $O(V^2)$; ningún parser limita átomos/enlaces.
- **Impacto:** pánico en debug/fuzz o SMILES inválido; congelamiento con entradas de 50–100 KB.
- **Remediación:** `unsigned_abs()`, limitar carga a `-15..=15`, mapas `AtomId → índice` y topes de átomos/enlaces.

### [SEC-42] Inyección de fórmulas y delimitadores en `copy_tsv`/`copy_markdown`
- **Ubicación:** `crates/crisol-ui-kit/src/components/data_grid.rs:89-144`
- **CWE:** CWE-1236, CWE-116
- **Causa raíz:** el texto de celdas y cabeceras se emite sin neutralizar `=`, `+`, `-`, `@` al inicio ni escapar `\t`, `\r`, `\n`, `|`.
- **Impacto:** fórmulas ejecutadas al pegar en hojas de cálculo y forjado de filas/columnas.
- **Remediación:** prefijar `'` a texto con disparadores, entrecomillar o sanear separadores y escapar `|` en Markdown.

### [SEC-43] JS/WASM, demo web y scripts auxiliares
- **Ubicación:** `crates/crisol-wasm/js/index.js:4-11, 59-94`, `docs-site/public/demo/index.html:98-118`, `crates/crisol-wasm/scripts/remote-browser-test.sh:18-27`, `crates/crisol-c/check.sh:1-13`, `examples/scenes/scenes.rs:364-370`
- **CWE:** CWE-20, CWE-319, CWE-346, CWE-377
- **Causa raíz:** `decode` no valida longitudes ni tipos; el timer de 100 ms no se limpia al cerrar y `send` ignora `readyState`; `moduleReady` cachea un rechazo; `ws://` sin advertencia; `postMessage(.., '*')` y listener sin comprobar `event.origin`; `python3 -m http.server 8011` sin `--bind`, logs en `/tmp` fijos y Chrome con `--no-sandbox`; `check.sh` compila a `/tmp/crisol-c-abi` y tiene el shebang en la línea 2; `save_to_temp` escribe `temp_dir().join(name)` sin sanear.
- **Impacto:** excepciones no controladas, fuga de timers, exposición del servidor de prueba en red y carreras de symlink en `/tmp`.
- **Remediación:** validar frames, limpiar timers, validar `origin`, usar `--bind 127.0.0.1` y `mktemp -d`, y sanear nombres con `file_name()` y `create_new`.

### [SEC-44] Riesgo de UAF concurrente y punteros sin alinear en `crisol-c`
- **Ubicación:** `crates/crisol-c/src/lib.rs:116-122, 173-186, 224-263, 351-371`
- **CWE:** CWE-416, CWE-758
- **Causa raíz:** `crisol_host_run` suelta el `Mutex` y se bloquea en el bucle nativo; llamar a `crisol_host_free` desde otro hilo libera `CrisolHost` en uso. Los punteros crudos se desreferencian sin `is_aligned()`.
- **Impacto:** use-after-free y UB con structs empaquetados.
- **Remediación:** documentar propiedad única en `crisol.h` o usar `Arc`, y comprobar alineación.

### [SEC-45] Cobertura incompleta de auditoría de dependencias
- **Ubicación:** `deny.toml:4-5, 13-15`, `.github/workflows/ci.yml:170-186`
- **CWE:** CWE-1104
- **Causa raíz:** `all-features = false` deja fuera dependencias opcionales (`rusqlite`, `arrow`, `parquet`, `wasmtime`); el job `security` solo audita el `Cargo.lock` raíz, no `crates/crisol-wasm/Cargo.lock` ni `web/Cargo.lock`; existe una excepción `RUSTSEC-2026-0543`; `cargo-audit` no estaba instalado localmente, por lo que no se pudo ejecutar durante esta auditoría.
- **Impacto:** advisories en dependencias opcionales o en los lockfiles satélite pueden pasar inadvertidos.
- **Remediación:** `all-features = true`, auditar los tres lockfiles y revisar periódicamente la excepción.

---

## 7. Hallazgos de Severidad Baja e Informativos (`SEC-46` – `SEC-58`)

| ID | Ubicación | CWE | Descripción | Remediación |
|---|---|---|---|---|
| `SEC-46` | `clients/go/main.go:74-97, 140-143` | CWE-404 | `fail()` usa `os.Exit(1)` y omite los `defer`; quedan procesos `crisol` y `crisol-conformance-*.json` en `/tmp`. | Extraer `run() error`, comprobar `specFile.Close()` y llamar a `Wait()` tras `Kill()`. |
| `SEC-47` | `crates/crisol-host/src/runtime/events.rs:41-50`, `runtime.rs:386-389`, `view.rs:344, 417`, `crates/crisol-mol3d/src/actions.rs:127-144`, `crates/crisol-chem2d/src/editor.rs:141` | CWE-770 | `ActionQueue` y `toasts` headless sin tope, `grid_states`/`plot_states` sin poda, `Mol3dViewer` acumula superficies/mediciones (`ToggleMillerPlane` siempre añade), `History::new()` sin límite. | Topes, poda al aplicar parches, alternar planos y `History::with_limit`. |
| `SEC-48` | `crates/crisol-remote/src/lib.rs:210-236, 303-310, 405-415` | CWE-400 | Se ignoran `FIN`/`RSV` y la continuación; `payload.to_vec()` más copias de `read_frame` multiplican la memoria por frame (~5–6×); `Message::Data` de nivel superior se descarta. | Rechazar RSV, reensamblar fragmentos con tope y evitar clones. |
| `SEC-49` | `crates/crisol-agent/src/mcp.rs:197-202, 249-292, 432-440`, `automation.rs:74-98`, `src/bin/crisol-mcp.rs:58-61`, `crates/crisol-core/src/agent/permissions.rs:6-22` | CWE-778, CWE-214, CWE-532 | `names` sobrescribe nombres duplicados; `Automation::replay` sin `Permissions`; auditoría sin `command_id`/ruta del parche; `CRISOL_CONFIRM` en el entorno; `Debug` imprime el token en claro. | Registrar id/ruta, leer el token de archivo, `Debug` redactado y desambiguar nombres. |
| `SEC-50` | `crates/crisol-python/src/lib.rs:338-343`, `crates/crisol-core/src/data/arrow_ipc.rs:154-166` | CWE-195 | `u64 as i64` convierte valores `> i64::MAX` en negativos; `_register_dataset` captura `Exception` de forma amplia. | `i64::try_from`, error explícito y excepción acotada. |
| `SEC-51` | `crates/crisol-geo/src/lib.rs:273-279` | CWE-319, CWE-918 | `TileGrid::url` no exige `https://` ni filtra esquemas/hosts. | Constructor validado y documentar bloqueo de loopback/link-local/privadas. |
| `SEC-52` | `crates/crisol-core/src/jobs.rs:335-478` | CWE-400, CWE-772 | Un hilo del SO por trabajo, `JoinHandle`/tokens nunca podados y `Drop` bloqueante. | Pool acotado y poda en `drain()`. |
| `SEC-53` | `crates/crisol-core/src/state/layout/mod.rs:284-346`, `state/project.rs:169-176`, `state/documents.rs:46-51, 146-192`, `crates/crisol-ui-kit/src/widgets/keyboard_menu.rs:28-37, 149-155` | CWE-502 | `EditorGroupId` duplicados duplican subárboles ($2^k$); `Project::load` no normaliza `workspace`; `Documents.active` y `KeyboardMenuState.group` pueden desbordar. | Reasignar IDs, normalizar y acotar índices. |
| `SEC-54` | `crates/crisol-chem2d/src/molfile.rs:39-79, 194-199, 311-318` | CWE-93 | Saltos de línea en `name` desplazan la cabecera y permiten inyectar `$$$$`/propiedades SDF; con ≥1000 átomos/enlaces se rompen las columnas fijas V2000. | Sanear `name` y usar V3000 sobre 999. |
| `SEC-55` | `crates/crisol-wasm/src/web.rs:157-163`, `web/src/lib.rs:41-57`, `crates/crisol-wasm/pkg/crisol-wasm-0.1.3.tgz`, `crates/crisol-platform-probe/src/main.rs:292-334` | CWE-248, CWE-362 | `borrow_mut` mantenido durante `host.show` puede entrar en pánico con reentrancia; `WebHandle::start` sin guarda; tarball obsoleto; la sonda cierra la ventana antes de guardar la captura. | `try_borrow*`, guarda de doble inicio, retirar el tarball y usar dos banderas. |
| `SEC-56` | `fuzz/fuzz_targets/workbook.rs:11-18`, `crates/crisol-c/src/lib.rs:37-41` | CWE-377, CWE-391 | Directorio predecible `/tmp/crisol-fuzz-<pid>`; `text()` devuelve `NULL` sin `set_error`. | `tempfile::tempdir()` y registrar el error. |
| `SEC-57` (Info) | `src/app/devtools/state_tree.rs:12-41`, `crates/crisol-viewer/src/viewer/registry.rs:284`, `src/components/agent.rs:243-285` | CWE-400, CWE-694, CWE-1007 | Con filtro vacío DevTools expande todo el árbol; la clave de textura `name:len` colisiona; los controles Bidi se muestran sin neutralizar y `Approve(usize)` usa índices posicionales. | Filtro no vacío, hash de contenido en la clave, marcar Bidi e IDs estables. |
| `SEC-58` (Info) | `crates/crisol-c/Cargo.toml`, `crisol-extensions/Cargo.toml`, `crisol-platform-probe/Cargo.toml`, `crisol-wasm/Cargo.toml`, `web/Cargo.toml`, `crates/crisol-chem-core/src/element.rs:6-18`, `crates/crisol-mol3d/src/spatial.rs:38-41`, `crates/crisol-wasm/scripts/generate-types.mjs:22-52` | CWE-710, CWE-682 | Faltan `[lints] workspace = true`, `indexing_slicing` y `string_slice`; `Element(u8)` transparente acepta valores >118; `SpatialGrid::key` resta `origin.x` a `y` y `z`; `generate-types.mjs` no valida identificadores. | Heredar lints, validar `Element`, corregir `origin` y validar identificadores TS. |

---

## 8. Plan Priorizado de Mitigación

### P0 — Bloqueantes (críticas e inyecciones)
1. **`SEC-01`**: autenticación por token y política de permisos en `crisol-remote`; negar bind no loopback sin auth.
2. **`SEC-02`, `SEC-03`, `SEC-12`, `SEC-44`**: corregir la propiedad Arrow (`ptr::replace` + `empty()`), validar alineación y `release`, y endurecer `crisol-c` con `try_with`.
3. **`SEC-04`, `SEC-08`–`SEC-11`**: fuel, límites de memoria, firma obligatoria y límites en `host_read_file`/`host_log` del sandbox de extensiones.
4. **`SEC-05`, `SEC-34`**: validar `.zarray` (`dimension_separator`, chunks, shape).
5. **`SEC-06`**: pasar entradas por `env:` y fijar acciones a SHA completos.
6. **`SEC-07`, `SEC-13`, `SEC-25`**: restringir `apply_patch` del agente, validar `CommandId` y escapar exportadores.

### P1 — Sandbox, parsers y DoS
- Límites de tamaño/recursión/memoria: `SEC-14`–`SEC-23`, `SEC-29`, `SEC-32`, `SEC-37`–`SEC-39`, `SEC-41`.
- Validación en `Deserialize` con `try_from`: `SEC-21`, `SEC-53`.
- Robustez del protocolo remoto: `SEC-16`, `SEC-17`, `SEC-27`, `SEC-48`.
- Aritmética y bucles en gráficos/GPU: `SEC-22`, `SEC-24`, `SEC-39`, `SEC-40`.

### P2 — Endurecimiento
- Permisos de archivos y temporales: `SEC-33`, `SEC-43`, `SEC-56`.
- Auditoría de dependencias: `SEC-45` (`all-features = true`, los tres lockfiles).
- Exportaciones y UX segura: `SEC-35`, `SEC-36`, `SEC-42`, `SEC-54`.
- Lints y fuzzing: `SEC-58`; ampliar `fuzz/fuzz_targets/plot.rs` a todas las `Scale` y valores extremos (`SEC-22`) y eliminar el artefacto de crash ya corregido.
- Resto de hallazgos bajos e informativos: `SEC-26`, `SEC-28`–`SEC-31`, `SEC-46`, `SEC-47`, `SEC-49`–`SEC-52`, `SEC-55`, `SEC-57`.

---

## 9. Limitaciones de esta auditoría
- Revisión **estática**: no se ejecutaron PoC ni fuzzing dinámico, por lo que los impactos son razonados sobre el código.
- Los hallazgos se consolidaron a partir de cuatro revisiones independientes por área; los puntos más críticos (`SEC-01`, `SEC-02`, `SEC-03`, `SEC-04`, `SEC-05`, `SEC-07`, `SEC-13`, `SEC-14`, `SEC-15`, `SEC-22` en `axis.rs`) se contrastaron manualmente con el código fuente. El resto debe validarse antes de corregir.
- `cargo-audit` no estaba disponible en el entorno, por lo que no se auditaron advisories de dependencias contra RustSec.
- Las versiones de dependencias y la existencia de los commits citados (p. ej. `6711ac8`) se tomaron de los informes y de `Cargo.lock`; no se verificó el historial git.

---

## 10. Registro acumulado de remediación

Estado por hallazgo tras la implementación y las pruebas de regresión. `Resuelto` significa
que la mitigación está en el código y cubierta por una prueba o una comprobación
reproducible; `Mitigado` reduce la superficie pero conserva una limitación conocida;
`Parcial` cubre solo una parte del hallazgo.

| ID | Estado | Evidencia y cambio principal |
|---|---|---|
| `SEC-01` | Resuelto | Token bearer, rechazo de bind no loopback sin auth, `Origin` duplicado y `null`, timeout de lectura; `cargo test -p crisol-remote` (7 pruebas de integración + frames). |
| `SEC-02` | Resuelto | Propiedad/alineación/release de Arrow en el ABI C; `cargo test -p crisol-c --lib` (`an_arrow_dataset_round_trips_through_the_c_abi`). |
| `SEC-03` | Resuelto | Límites de filas, lotes y bytes en el stream Arrow de Python; `cargo test -p crisol-python` y `cargo check -p crisol-python`. |
| `SEC-04` | Resuelto | Fuel, pila acotada, `StoreLimits`, una memoria/tabla/instancia; pruebas de componentes de `crisol-extensions`. |
| `SEC-05` | Resuelto | Validación de `dimension_separator`, chunks, overflow y topes de Zarr; `cargo test -p crisol-core zarr`. |
| `SEC-06` | Resuelto | `inputs.theme` pasa por `env: THEME` citado y todas las acciones externas están fijadas a SHA completo en `.github/workflows`. |
| `SEC-07` | Resuelto | `apply_patch` bloquea `/commands`, `/menus`, ids, raíz y hojas estructurales; `cargo test -p crisol-agent --test agent apply_patch_cannot_rewrite_commands_or_button_ids`. |
| `SEC-08` | Resuelto | Firma obligatoria con verificador, rechazo de symlink que escapa, registro solo HTTPS y actualización semántica; `cargo test -p crisol-extensions`. |
| `SEC-09` | Resuelto | Topes por string/JSON/log, fuel por byte y buffers acotados; pruebas de `crisol-extensions`. |
| `SEC-10` | Resuelto | Permiso antes de `canonicalize`, validación de `out_ptr`/`out_cap`, límites de memoria y rechazo de prefijos vacíos; pruebas de extensiones. |
| `SEC-11` | Resuelto | `alloc` obligatorio, puntero cero rechazado y `read_command` seguro; módulos C/Rust reconstruidos y pruebas de extensiones. |
| `SEC-12` | Resuelto | `try_with`/`try_borrow` en TLS; `cargo test -p crisol-c --lib` (`a_panic_across_the_c_boundary_returns_an_error`). |
| `SEC-13` | Resuelto | `CommandId` valida al deserializar y los exportadores usan literales escapados; `cargo test -p crisol-core journal` y `command`. |
| `SEC-14` | Resuelto | `maxFrameBytes = 16 MiB` antes de reservar en Go. |
| `SEC-15` | Resuelto | Lector MCP con tope de línea y prueba `an_oversized_stdio_line_is_rejected_without_buffering_it_all`. |
| `SEC-16` | Resuelto | Deadline global de handshake, timeout de lectura de 60 s y de escritura; sin conexiones inactivas permanentes. |
| `SEC-17` | Resuelto | `Host::try_set_dataset` con máximo de datasets y presupuesto de celdas; `datasets_are_bounded_by_count`. |
| `SEC-18` | Resuelto | Límites de `PlotSpec`, píxeles totales, índice `usize` y altura headless acotada; pruebas de `crisol-plot-core`. |
| `SEC-19` | Resuelto | Prevalidación de tamaños/ratio ZIP, tope global de celdas y bytes de libro; pruebas de `crisol-core` y `crisol-viewer`. |
| `SEC-20` | Resuelto | Profundidad en consultas, `When`, punteros JSON, `math_text`, árboles y `History`; pruebas `deeply_nested_or_long_expressions_are_rejected`, `a_long_boolean_chain_is_rejected...`, `a_deep_pointer_is_rejected`. |
| `SEC-21` | Resuelto | `try_from` valida `Dataset`, `TextFile`, `Table`, `History` y `FilterSettings`; índices densos en `cycle_basis`; pruebas `forged_*`. |
| `SEC-22` | Resuelto | `axis.rs` rechaza spans no finitos y usa rangos comprobados; prueba de span extremo. |
| `SEC-23` | Resuelto | Topes de simetría/átomos, deduplicación hash en CIF, celdas y enlaces acotados, grado/DFS/anillos limitados; `a_small_file_cannot_expand_to_unbounded_atoms`. |
| `SEC-24` | Resuelto | Evicción de buffers GPU, clave por capa, límite `max_buffer_size`, límite de textura y `PollType::Wait` con timeout; pruebas reales `the_line_buffer_cache_is_bounded_on_a_real_device` y `a_pick_larger_than_the_texture_limit_returns_none`. |
| `SEC-25` | Resuelto | Confirmación de un solo uso ligada al comando, botones destructivos sensibles, comandos deshabilitados y `confirm()` acumulativo; pruebas de agente. |
| `SEC-26` | Resuelto | Comparación de digests SHA-256 de longitud fija; prueba de comandos y confirmación. |
| `SEC-27` | Resuelto | Línea de petición, `Upgrade`, `Connection`, versión, `Host`, `Origin` duplicado y política `null`; pruebas de `crisol-remote`. |
| `SEC-28` | Resuelto | Rutas ancladas con `runtime.Caller`, `CRISOL_SIDECAR` absoluto y entorno mínimo en el cliente Go. |
| `SEC-29` | Resuelto | Presupuesto de bytes/nodos/profundidad del spec y tope de frame también al escribir; `cargo test -p crisol-host`. |
| `SEC-30` | Resuelto | `NativeWorkbench::apply_patch` aplica al host y solo confirma el JSON tras el éxito. |
| `SEC-31` | Resuelto | Drenaje por instantánea acotada, `check_signals` y máximo de frames por `step`. |
| `SEC-32` | Resuelto | Lector común con `take(MAX+1)` y rechazo por tamaño; prueba `a_loader_rejects_a_file_over_the_read_limit`. |
| `SEC-33` | Resuelto | Directorios `0o700` y archivos `0o600`; prueba Unix `atomic_writes_are_private_to_the_owner`. |
| `SEC-34` | Resuelto | Chunks cero, overflow y elementos totales de Zarr rechazados; pruebas de `scientific.rs`. |
| `SEC-35` | Resuelto | Parseo de color no ASCII sin cortes UTF-8; prueba de tema. |
| `SEC-36` | Resuelto | Prefijos canónicos sin `..`, rutas absolutas, barras invertidas ni controles Bidi; comparación exacta de capacidades, ids prefijados y límites del ABI. Prueba `filesystem_prefixes_reject_traversal_root_and_controls`. |
| `SEC-37` | Resuelto | `progress_handler` con deadline de 5 s y blobs limitados a 1 MiB; pruebas de SQLite. `rusqlite` sube a 0.41/libsqlite3-sys 0.39.1 para cubrir RUSTSEC-2026-0459. |
| `SEC-38` | Resuelto | Caché por hash de contenido, dump hexadecimal acotado, SVG limitado y límites de imagen; pruebas de `crisol-viewer`. |
| `SEC-39` | Resuelto | `TileGrid`/zoom, celdas de decimación, ventana de espectrograma, FFT y superficie acotadas; pruebas de `crisol-geo` y `crisol-plot-core`. |
| `SEC-40` | Resuelto | `SettingsSchema` normaliza rangos y valores finitos; exportadores SVG/PDF omiten geometría no finita; controles usan `finite_clamp`/rangos ordenados. |
| `SEC-41` | Resuelto | `charge.unsigned_abs()`, límite de átomos SMILES y `find` iterativo; pruebas `the_most_negative_charge_does_not_overflow`. |
| `SEC-42` | Resuelto | `copy_tsv`/`copy_markdown` neutralizan fórmulas y separadores; prueba `copied_text_is_neutralized_for_spreadsheets_and_markdown`. |
| `SEC-43` | Resuelto | `decode` valida longitud/tipo, timers y `readyState`, `origin` comprobado, `--bind 127.0.0.1`, `mktemp -d` y nombres saneados. |
| `SEC-44` | Resuelto | Alineación de entrada/salida Arrow y contrato de propiedad única documentado en `crisol.h`; pruebas del ABI C. |
| `SEC-45` | Resuelto | `deny.toml` con `all-features = true` y auditoría de los tres lockfiles en CI. |
| `SEC-46` | Resuelto | Cliente Go con `run() error`, `defer` de limpieza, `Close` comprobado y `Kill`+`Wait`. |
| `SEC-47` | Resuelto | Topes en `ActionQueue`, toasts, mediciones, poliedros, planos, poros, interacciones, superficies e `History`. |
| `SEC-48` | Resuelto | Se rechazan RSV y frames fragmentados; `decode_message` lee el prefijo y el JSON directamente del payload, sin `to_vec` ni segunda reserva. Prueba `a_length_prefixed_payload_is_decoded_without_an_extra_copy`. |
| `SEC-49` | Resuelto | Nombres duplicados desambiguados, replay con `Permissions`, token desde archivo y `Debug` redactado. |
| `SEC-50` | Resuelto | `i64::try_from` en NumPy/Arrow y captura estrecha en `_register_dataset`; prueba `an_unsigned_value_above_i64_max_is_rejected`. |
| `SEC-51` | Resuelto | `TileGrid::try_url` exige HTTPS y bloquea loopback/privadas; pruebas `tile_urls_require_https_and_a_public_host` y zoom extremo. |
| `SEC-52` | Resuelto | Pool acotado a 8 workers, cola con tope y poda de `JoinHandle`; prueba `many_jobs_run_on_a_bounded_pool`. |
| `SEC-53` | Resuelto | Ids de grupo duplicados reasignados, `Workspace::normalize` en carga y layouts nombrados normalizados; prueba `duplicate_group_ids_are_reassigned_on_normalize`. |
| `SEC-54` | Resuelto | Nombre saneado, `$$$$` neutralizado y V3000 sobre 999 átomos/enlaces; prueba `a_record_name_cannot_inject_a_newline_or_an_sdf_delimiter`. |
| `SEC-55` | Resuelto | `try_borrow*`, guarda de doble inicio, tarball obsoleto retirado y sonda con bandera `requested` separada de `finished`. |
| `SEC-56` | Resuelto | `tempfile::tempdir()` en fuzz y `text()` registra el error antes de devolver `NULL`. |
| `SEC-57` | Resuelto | Bidi neutralizado, DevTools no expande con filtro vacío y textura claveada por hash de contenido. |
| `SEC-58` | Resuelto | `Element` valida `1..=118`, `SpatialGrid::key` resta el origen de cada eje y `generate-types.mjs` valida identificadores. `crisol-c`/`crisol-extensions` heredan `[workspace.lints]`; `platform-probe`, `wasm` y `web` declaran el mismo bloque con `[lints] workspace = true`, y el código compartido de galería tiene una exención local documentada. |

### Verificación acumulada

- `cargo test --workspace --all-targets` — pasa completo.
- `cargo clippy --workspace --all-targets -- -D warnings` — pasa.
- `cargo fmt --all` — aplicado.
- `cargo test -p crisol --test line_limit` — pasa (límite de 500 líneas).
- Pruebas específicas citadas en la tabla: `crisol-remote`, `crisol-extensions`, `crisol-agent`, `crisol-c`, `crisol-core`, `crisol-plot-core`, `crisol-viewer`, `crisol-geo`, `crisol-chem2d`, `crisol-mol3d` y `crisol-host`.
- GPU real: `cargo test -p crisol-plot --features gpu` y `cargo test -p crisol-mol3d --features gpu` ejecutan sobre el adaptador headless disponible.
- Lints satélite: `cargo clippy --manifest-path crates/crisol-platform-probe/Cargo.toml --all-targets -- -D warnings`, y los equivalentes wasm/web con `--target wasm32-unknown-unknown`.
- `cargo xtask check --allow-missing` — pasa: fmt, docs, ejemplos, ABI C, `cargo deny`, semver y compilación con Rust 1.95; solo se omiten Python/Go/wasm por herramientas ausentes.
- RUSTSEC-2026-0459 (SQLite page-cache) queda cubierto por `rusqlite 0.41` y `libsqlite3-sys 0.39.1`.
- Versión de publicación: `crisol 1.15.0`, `crisol-core 1.4.0`, `crisol-extension-sdk 1.12.0`, y química `1.0.1`. El tag `v1.15.0` publica la línea UI, el SDK y los parches de química; `crisol-core-v1.4.0` sigue siendo válido para el core.
