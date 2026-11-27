# Especificación de `crisol-core` y criterios de aceptación

> **Estado:** normativa. Acompaña a [`ROADMAP_CORE.md`](../ROADMAP_CORE.md): el roadmap dice
> *qué se hace y en qué orden*; este documento dice *qué debe cumplirse* y *con qué test se
> demuestra*. Una fase no está terminada mientras un requisito suyo no tenga test verde.
>
> **Estado de ejecución (2026-11-27):** fase 1 completa y fase 2 de comandos/teclas
> extraída. Los IDs activos de ambas fases están citados por un test y pasan en
> `cargo xtask spec-check`; el informe está en [`CORE_QA.md`](CORE_QA.md).
>
> Las palabras **DEBE**, **NO DEBE** y **PUEDE** son obligatorias en el sentido de RFC 2119.
> Cada requisito tiene un identificador estable (`CORE-DEP-01`). Los tests citan ese
> identificador en su nombre o en un comentario `// spec: CORE-DEP-01`, y
> `cargo xtask spec-check` falla si un requisito activo no tiene ningún test que lo cite.

## 0. Línea base (2026-11-27, Crisol 0.1.3 publicado)

Lo que existe hoy y **no puede empeorar** durante la extracción:

| Superficie | Medida actual | Dónde |
|---|---|---|
| Snapshots de UI | 34 PNG + 63 escenas de docs, cada uno a 1× y 2× (194 PNG) | `tests/snapshots/`, `tests/snapshots/doc-scenes/` |
| Tests | 791 escenarios en el workspace | `tests/*.rs`, `crates/*/tests/`, unitarios |
| Fuzz | `csv`, `spec`, `workbook` | `fuzz/fuzz_targets/` |
| Benchmarks / presupuestos | `csv`, `large_tree`, `palette_filter`, `plot_decimation`; `data_budget`, `stream_budget` | `benches/`, `tests/` |
| Snippets de docs | compilados y ejecutados | `docs-site/scripts/check-examples.sh`, `crates/*/tests/docs.rs` |
| Bindings | C ABI, Python (abi3 3.9+), npm/wasm, cliente Go | `crates/crisol-c`, `crates/crisol-python`, `crates/crisol-wasm`, `clients/go` |
| Release | 8 crates, 5 wheels, npm, docs | `.github/workflows/release.yml`, tag `v0.1.3` |

Antes de mover el primer archivo se congela esta línea base:

- **BASE-01** `cargo xtask baseline` guarda en `target/baseline/` la lista de tests con su
  resultado, el hash SHA-256 de cada snapshot PNG, la salida de `cargo tree -e normal` por
  crate, el tamaño de `crisol_wasm_bg.wasm` y los tiempos de los benchmarks.
- **BASE-02** Al final de cada fase, `cargo xtask baseline --compare` DEBE mostrar: los
  mismos tests o más, ninguno pasado a `ignore`, **los mismos hashes de snapshot**, y el
  wasm sin crecer más de un 2 %.

## 1. Dependencias y aislamiento

| ID | Requisito | Test |
|---|---|---|
| CORE-DEP-01 | `crisol-core` NO DEBE depender, directa ni transitivamente y con cualquier combinación de features, de `egui`, `eframe`, `egui-wgpu`, `egui_kittest`, `epaint`, `emath`, `ecolor`, `winit`, `wgpu` ni `glow`. | `xtask core-check`: `cargo tree -p crisol-core --all-features -e normal,build,dev` + `grep`; y otra vez por cada feature sola. |
| CORE-DEP-02 | Con las features por defecto, el core DEBE tener como mucho `serde`, `serde_json` y `thiserror` como dependencias normales. | `xtask core-check` compara `cargo tree --depth 1` con `xtask/core-deps.allow`. |
| CORE-DEP-03 | Las features pesadas (`workbook`, `arrow`, `parquet`, `sqlite`, `schema`) DEBEN ser opcionales y no se activan entre sí salvo `parquet → arrow`. | Matriz de features en `core-check` (cada feature sola + todas + ninguna). |
| CORE-DEP-04 | `cargo deny check` DEBE pasar: licencias MIT/Apache/BSD/ISC/Zlib/Unicode, sin advisories y sin duplicados nuevos frente a la línea base. | `cargo deny check` en `xtask check`, ya no como paso opcional. |
| CORE-DEP-05 | `crisol` (UI) DEBE depender de `crisol-core` con `version = "=X.Y.Z"` dentro del workspace y re-exportar sus módulos con los mismos paths públicos que hoy. | `tests/reexports.rs`: un `use` por cada path público de 0.1.3 compila. |
| CORE-DEP-06 | El core DEBE llevar `#![forbid(unsafe_code)]` y `#![deny(missing_docs)]`. | `clippy` + `rustdoc -D warnings`. |

## 2. API pública

| ID | Requisito | Test |
|---|---|---|
| CORE-API-01 | Ninguna firma pública del core DEBE nombrar un tipo de egui ni de su ecosistema. | `xtask core-check` busca `egui`, `epaint`, `emath` y `ecolor` en `cargo doc --output-format json` (rustdoc JSON). |
| CORE-API-02 | Todo `enum` y todo `struct` con campos públicos que pueda crecer DEBE llevar `#[non_exhaustive]`; un `struct` de configuración DEBE implementar `Default`. | `xtask api-lint` sobre rustdoc JSON. |
| CORE-API-03 | Los errores DEBEN ser tipos propios (`thiserror`), `Send + Sync + 'static`, sin `String` como único contenido cuando la causa sea estructurable. | Test de compilación `assert_impl_all!(Error: Send, Sync)` por cada error. |
| CORE-API-04 | En código de producción NO DEBE haber `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!` ni indexación sin comprobar sobre datos de entrada. | `clippy::{unwrap_used, expect_used, panic, indexing_slicing}` = `deny` en el core (no en tests). |
| CORE-API-05 | Los tipos de datos públicos DEBEN implementar `Debug`, `Clone` y, con la feature `serde`, `Serialize` y `Deserialize`, con un nombre de campo estable (`rename_all = "snake_case"`). | `tests/serde_roundtrip.rs` movido al core; un round-trip por tipo. |
| CORE-API-06 | A partir de 1.0, ningún cambio DEBE romper SemVer sin subir la versión mayor. | `cargo semver-checks check-release -p crisol-core` contra la última versión publicada. Desde 0.2 se ejecuta como aviso y desde 1.0 bloquea. |
| CORE-API-07 | Cada ítem público DEBE tener un ejemplo de doc que compile; los de I/O usan `no_run`. | `cargo test --doc -p crisol-core` y `xtask api-lint` cuenta ejemplos. |

## 3. Determinismo y estado

| ID | Requisito | Test |
|---|---|---|
| CORE-DET-01 | Con las mismas entradas, toda operación del core DEBE devolver el mismo resultado byte a byte: nada de `HashMap` en salidas serializadas (se usa `BTreeMap` o `IndexMap`), y ni reloj ni aleatoriedad sin inyectar. | `tests/determinism.rs`: serializar el mismo workspace 100 veces en hilos distintos da el mismo SHA-256. |
| CORE-DET-02 | El tiempo DEBE entrar por un trait `Clock`, con `SystemClock` en nativo, `PerformanceClock` en wasm y `ManualClock` para tests. | Los tests de history, jobs y debounce usan `ManualClock` y no llaman a `sleep`. |
| CORE-DET-03 | El formato persistido (workspace, session, recovery y keybindings) DEBE llevar `version` y una migración probada desde **cada** versión anterior publicada. | `tests/fixtures/persist/v*/` + `tests/migrations.rs`: cada fixture carga, migra y hace round-trip. |
| CORE-DET-04 | Las escrituras a disco DEBEN ser atómicas (archivo temporal + `fsync` + `rename`) y, si fallan, dejar intacto el archivo previo. | `tests/storage.rs` con un escritor que falla a mitad: el archivo original no cambia. |
| CORE-DET-05 | `History` DEBE garantizar que `undo` seguido de `redo` vuelve al estado exacto y que un comando fallido no deja estado parcial. | Tests de propiedades con `proptest`: secuencias aleatorias de 1–200 comandos. |

## 4. Entrada y comandos (fase 2)

| ID | Requisito | Test |
|---|---|---|
| CORE-KEY-01 | `Key` y `Modifiers` DEBEN cubrir todas las variantes de `egui::Key` 0.37. | `crisol/tests/key_adapter.rs`: un `match` exhaustivo de egui → core → egui da la identidad para cada variante. |
| CORE-KEY-02 | `Display`/`FromStr` DEBEN ser estables y simétricos (`"Ctrl+Shift+K"`), y `Cmd` se normaliza en macOS. | Round-trip de todas las teclas × 16 combinaciones de modificadores. |
| CORE-KEY-03 | Las secuencias (`Ctrl+K Ctrl+S`) DEBEN resolverse en el core, con un timeout inyectado por `Clock`. | `tests/chords.rs` con `ManualClock`. |
| CORE-KEY-04 | La resolución de conflictos y `when` DEBE dar exactamente los mismos resultados que en 0.1.3. | **Paridad**: tabla de 0.1.3 grabada en `tests/fixtures/keybindings/golden.json`; el core la reproduce entera (§7). |

## 5. Pixel perfect

La UI es la que pinta, pero el core aporta colores, métricas y temas. La regla es que
**mover algo al core no puede cambiar ningún píxel**.

### 5.1 Entorno de referencia

- **PIX-ENV-01** El renderer de referencia es `egui_kittest` con wgpu sobre **lavapipe**
  (Mesa Vulkan por software), en Ubuntu 24.04 x86_64 con `mesa-vulkan-drivers`. Es el
  único entorno donde los snapshots se comparan bit a bit.
- **PIX-ENV-02** Las fuentes DEBEN venir embebidas (`default_fonts` + las de
  `src/foundation/fonts.rs`). Un snapshot no puede depender de fuentes del sistema; si se
  carga una, el test falla.
- **PIX-ENV-03** Cada snapshot fija `pixels_per_point`, tamaño, tema, `step_dt` y número de
  pasos, y desactiva las animaciones. Ninguno depende del reloj real.
- **PIX-ENV-04** `cargo xtask pixels` ejecuta la suite de snapshots dentro del contenedor
  `ghcr.io/<repo>/pixels:<hash de Cargo.lock>` (Ubuntu 24.04 + Mesa fijado). En local y en
  CI se usa el mismo contenedor, así que "en mi máquina pasa" no cuenta.

### 5.2 Umbrales

| ID | Requisito | Test |
|---|---|---|
| PIX-01 | En el entorno de referencia, cada snapshot DEBE ser **idéntico**: `threshold = 0.0` y `failed_pixel_count_threshold = 0`. | `SnapshotOptions` común en `tests/common/mod.rs`; ningún test lo sobrescribe (`xtask style-lint` lo comprueba). |
| PIX-02 | Fuera de la referencia (macOS Metal, Windows D3D12, GPU reales) se tolera hasta `threshold = 0.6` y un 0,1 % de píxeles, y se suben los diffs como artefacto. | `platform-pixels.yml` con `--compare tests/snapshots`. |
| PIX-03 | Cada snapshot DEBE existir a 1× y a 2× `pixels_per_point`. | `xtask pixels` comprueba que cada `<name>.png` tenga su `<name>@2x.png`. |
| PIX-04 | Cada tema publicado (`ThemeId::ALL`) DEBE tener al menos el snapshot `workbench-<id>` y el `components-<id>`. | Test generado que recorre `ThemeId::ALL`. |
| PIX-05 | Actualizar un snapshot (`UPDATE_SNAPSHOTS=1`) DEBE ir en un commit propio que solo toque PNG y explique el cambio visual. | `xtask style-lint` en el hook de commit: un PNG junto a código Rust en el mismo commit falla. |

### 5.3 Paridad de color y métricas

| ID | Requisito | Test |
|---|---|---|
| PIX-COL-01 | `crisol_core::Rgba` ↔ `egui::Color32` DEBE ser una biyección sin pérdida en sRGB 8 bits con alfa premultiplicado igual que `Color32`. | Test exhaustivo de las 2³² combinaciones, en release y en paralelo con `rayon`; menos de 30 s. |
| PIX-COL-02 | Cada token de color de cada tema DEBE coincidir byte a byte con el valor de 0.1.3. | `tests/fixtures/theme/golden-0.1.3.json` (generado antes de mover) frente a `Theme::tokens()`. |
| PIX-MET-01 | Las métricas (espaciado, radios, alturas de fila, tamaños de fuente) DEBEN coincidir en `f32` exacto con 0.1.3. | `tests/fixtures/metrics/golden-0.1.3.json`. |
| PIX-MET-02 | Las conversiones de unidades del core (puntos ↔ píxeles) DEBEN redondear como `emath` (`round_to_pixels`). | Tabla de 10 000 valores aleatorios fijados con semilla, contrastada con `emath`. El test vive en la UI. |

## 6. Plataformas y compilación

### 6.1 Matriz de targets

| Target | Core | UI | Cómo se verifica | Bloquea release |
|---|:-:|:-:|---|:-:|
| `x86_64-unknown-linux-gnu` | ✓ | ✓ | tests completos + pixels referencia | sí |
| `aarch64-unknown-linux-gnu` | ✓ | ✓ | tests en runner arm64 nativo | sí |
| `x86_64-apple-darwin` | ✓ | ✓ | tests + `platform-pixels` | sí |
| `aarch64-apple-darwin` | ✓ | ✓ | tests + `platform-pixels` | sí |
| `x86_64-pc-windows-msvc` | ✓ | ✓ | tests + `platform-pixels` | sí |
| `aarch64-pc-windows-msvc` | ✓ | ✓ | `check` + `platform-pixels` (`windows-11-arm`) | no (aviso) |
| `wasm32-unknown-unknown` | ✓ | ✓ | `wasm-pack test --headless --chrome` + build de la demo | sí |
| `wasm32-wasip2` | ✓ | — | `cargo test -p crisol-core --target wasm32-wasip2` con `wasmtime` | sí desde 0.3 |
| `x86_64-unknown-linux-musl` | ✓ | — | `cargo check` | no |
| MSRV 1.95 | ✓ | ✓ | `cargo +1.95 check --workspace --locked` | sí |

### 6.2 Requisitos

| ID | Requisito | Test |
|---|---|---|
| PLAT-01 | El core DEBE compilar en `wasm32-unknown-unknown` con **todas** las features que lo admitan (todo salvo `sqlite`) sin flags extra ni `getrandom/js` en las features por defecto. | `xtask core-check --target wasm32-unknown-unknown`. |
| PLAT-02 | Con la feature `threads` desactivada, el core NO DEBE usar `std::thread`, `std::time::Instant` ni `std::fs`; en wasm se usa la cola cooperativa y `Clock`. | `clippy::disallowed_methods` en `clippy.toml` para `cfg(target_arch = "wasm32")`. |
| PLAT-03 | `cargo xtask wasm` DEBE ser el único comando para tener el paquete web: instala el target si falta, comprueba `wasm-pack` y `wasm-bindgen-cli` en la versión de `Cargo.lock`, compila, genera los tipos y deja `crates/crisol-wasm/pkg` y el `.tgz`. | Test de humo en CI: un runner limpio ejecuta solo `cargo xtask wasm` y el resultado carga en Chrome headless. |
| PLAT-04 | `cargo xtask doctor` DEBE informar qué falta en la máquina (targets, `wasm-pack`, `chromedriver`, `cargo-deny`, `cargo-semver-checks`, toolchain 1.95, paquetes de Linux) y cómo instalarlo, sin cambiar nada. | Revisión manual + test de que sale con código 0 o 1 según falten piezas. |
| PLAT-05 | `cargo xtask check` NO DEBE saltarse pasos en silencio: lo que falte es un error, salvo con `--allow-missing`, y entonces lo indica al final. | Hoy salta `semver-checks` y lo indica; con este cambio pasa a fallar. |
| PLAT-06 | El tamaño de `crisol_wasm_bg.wasm` (release, `wasm-opt -Oz`) NO DEBE crecer más de un 2 % por fase; el core solo, con las features por defecto, DEBE quedar por debajo de 400 KB. | `xtask baseline --compare` + `xtask wasm --size-report`. |
| PLAT-07 | Los wheels DEBEN cubrir linux x86_64/aarch64 (manylinux_2_28), macOS x86_64/arm64 y Windows amd64, e importarse en CPython 3.9 y 3.13. | Job `wheels-*` + `pytest` sobre el wheel instalado. |
| PLAT-08 | La C ABI DEBE generarse con `cbindgen`, sin diff frente a `crisol.h`, y compilarse con `gcc`, `clang` y MSVC. | `crates/crisol-c/check.sh` + job de Windows. |

## 7. Preparado para sustituir el core

El objetivo es poder cambiar la implementación de cada módulo **sin que la UI lo note**, y
demostrarlo con tests en vez de con confianza.

| ID | Requisito | Test |
|---|---|---|
| SWAP-01 | Cada subsistema (datos, comandos, estado, spec, protocolo, jobs) DEBE exponerse a la UI a través de una fachada estable en `crisol::core::*` (re-export). La UI NO DEBE importar `crisol_core::<módulo>::<interno>`. | `xtask style-lint`: grep de `crisol_core::` fuera de `src/core.rs`. |
| SWAP-02 | **Paridad antes de borrar**: al mover un módulo, la versión vieja se conserva tras `#[cfg(feature = "legacy-<módulo>")]` hasta que un test de paridad ejecute ambas sobre los mismos fixtures y compare salidas iguales. Después se borra en un commit propio. | `tests/parity/<módulo>.rs`; `xtask check` falla si existe una feature `legacy-*` sin su test de paridad. |
| SWAP-03 | Los fixtures de paridad DEBEN generarse con la versión publicada 0.1.3 (`cargo xtask golden --from crisol@0.1.3`) y guardarse en `tests/fixtures/golden/`. NO DEBEN regenerarse con el código nuevo. | `xtask golden --verify` comprueba que el hash coincide con el manifiesto firmado en el commit. |
| SWAP-04 | Los datos (`Dataset`, `Column`, `Query`) DEBEN tener una suite de conformidad independiente de la implementación (`crisol_core::data::conformance::run::<Impl>()`), para que una implementación nueva (Arrow nativo, columnas `f32`, backend remoto) se valide con el mismo test. | La implementación actual pasa la suite; la suite se publica como módulo bajo la feature `conformance`. |
| SWAP-05 | El protocolo y el spec DEBEN validarse contra los clientes de conformidad (`clients/`), el JSON Schema generado y fixtures de mensajes. Un cambio de bytes en un frame DEBE fallar. | `tests/protocol_conformance.rs` + `clients/go/check.sh` + snapshots de schema. |
| SWAP-06 | Cada fase DEBE poder revertirse cambiando una línea: la UI compila con la versión anterior del core fijando `crisol-core = "=0.N.0"`. | En el release de cada fase, un job compila `crisol` contra la versión anterior del core. |

## 8. Robustez

| ID | Requisito | Test |
|---|---|---|
| ROB-01 | Cada parser del core (CSV, workbook, query, spec, protocolo, persistencia, keybindings) DEBE tener un target de fuzz y correr 60 s sin fallos en cada fase y 1 h antes de 1.0. | `cargo xtask fuzz --time 60`; corpus en `fuzz/corpus/` versionado. |
| ROB-02 | Ningún parser DEBE aceptar una entrada que haga reservar más de 64 MB o recursar más de 128 niveles sin un límite configurable. | Tests con entradas adversarias (`tests/limits.rs`) + `dhat` en los presupuestos. |
| ROB-03 | Los presupuestos de datos (`data_budget`, `stream_budget`) y los benchmarks NO DEBEN empeorar más de un 5 % frente a la línea base. | `xtask budgets` + `xtask baseline --compare`. |
| ROB-04 | `JobQueue` DEBE terminar con todos los jobs cancelados o completados al hacer `drop`, sin hilos huérfanos; un job que entra en pánico se reporta como error. | `tests/jobs.rs` con `loom` para la cancelación. |
| ROB-05 | Cobertura de líneas del core ≥ 85 % y de ramas ≥ 75 %. | `cargo llvm-cov -p crisol-core --fail-under-lines 85`. |
| ROB-06 | Tests con `miri` sobre el core sin features pesadas. | `cargo +nightly miri test -p crisol-core --no-default-features --features serde,data`. |

## 9. Release

| ID | Requisito | Test |
|---|---|---|
| REL-01 | El tag DEBE coincidir con la versión de todos los manifiestos, de `CHANGELOG.md`, de `package.json`, de `pyproject.toml` y del plugin. | Job `versions` (ya existe). |
| REL-02 | La publicación DEBE ser idempotente: relanzar un release a medias salta lo ya publicado en crates.io, PyPI y npm. | Crates (salta versiones existentes y espera los 429) y npm ya lo cumplen; falta `skip-existing: true` en el paso de PyPI. |
| REL-03 | Antes de un tag DEBE pasar un ensayo `workflow_dispatch` del mismo commit. | Disciplina; `HANDOFF.md` lo lista. |
| REL-04 | Las docs desplegadas DEBEN construirse desde el mismo tag, con los snippets verificados y el skill sin diferencias (`build-skill.py --check`). | Jobs `versions` y `docs-npm`. |
| REL-05 | Al terminar el release, un job DEBE instalar desde los registros (`cargo add crisol@X`, `pip install crisol-workbench==X`, `npm i crisol@X`) y ejecutar un hola mundo. | Job `verify-published` (nuevo). |

## 10. Comandos

| Comando | Qué cubre | Estado |
|---|---|---|
| `cargo xtask check` | Suite completa de la UI y los bindings | existe |
| `cargo xtask core-check` | §1, §2, matriz de features y targets del core | existe |
| `cargo xtask pixels` | §5 dentro del contenedor de referencia | existe |
| `cargo xtask baseline [--compare]` | §0 | existe |
| `cargo xtask golden [--from\|--verify]` | §7 SWAP-03 | existe |
| `cargo xtask spec-check` | Todo ID activo tiene test | existe |
| `cargo xtask wasm` | PLAT-03 | existe |
| `cargo xtask doctor` | PLAT-04 | existe |
| `cargo xtask fuzz --time N` | ROB-01 | **nuevo, fase 5** |
| `cargo xtask snapshots` | Regenera PNG (PIX-05) | existe |
| `cargo xtask budgets` | ROB-03 | existe |

## 11. Requisitos por fase

Un requisito está **activo** desde la fase indicada; `spec-check` solo exige tests de los activos.

| Fase | Requisitos que se activan |
|---|---|
| 1 | BASE-*, CORE-DEP-*, CORE-API-01/04/05/06(aviso), CORE-DET-01/04, PIX-*, PLAT-01/03/04/05/06/07, SWAP-01/02/03/04, ROB-03, REL-* |
| 2 | CORE-KEY-*, CORE-DET-02, PLAT-02, SWAP-06 |
| 3 | CORE-DET-03/05; `wasm32-wasip2` pasa a bloquear (§6.1) |
| 4 | SWAP-05, PLAT-08 |
| 5 | CORE-API-02/03/07, ROB-01/02/04/05/06 |
| 6 | CORE-API-06 bloqueante; todo lo anterior al 100 % |
