//! Python bindings for crisol.
//!
//! The native module is intentionally small: it owns a `HostSpec`, a data set map, an
//! action queue, and the eframe window. The Pythonic layer in `python/crisol`
//! builds the spec, dispatches events, and exposes the decorators and widgets.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use arrow::array::{RecordBatch, RecordBatchReader, StructArray, make_array};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::ffi::{FFI_ArrowArray, FFI_ArrowSchema};
use arrow::ffi_stream::{FFI_ArrowArrayStream, RecordBatchStreamReader};
use crisol::data::{Dataset, dataset_from_batch};
use crisol_host::{ActionQueue, Host, HostAction, HostEvent, HostSpec, Patch, ToastSpec};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyCapsule, PyCapsuleMethods, PyDict, PyTuple};

use crisol_plot_core::spec::PlotSpec;
use crisol_plot_render::Format;

mod columns;
use columns::column_from_object;

/// Largest Arrow import accepted from Python before it is rejected.
const MAX_ARROW_ROWS: usize = 50_000_000;
const MAX_ARROW_BATCHES: usize = 1024;
const MAX_ARROW_BYTES: usize = 512 * 1024 * 1024;

/// The native workbench. Every method takes `&self`: Python handlers run while a method
/// is on the stack, and they may call back into `queue_patch`, `post`, or `wake`.
#[pyclass(name = "NativeWorkbench")]
struct NativeWorkbench {
    spec_json: Mutex<String>,
    actions: ActionQueue,
    posts: Arc<Mutex<VecDeque<Py<PyAny>>>>,
    datasets: Mutex<BTreeMap<String, Dataset>>,
    headless: Mutex<Option<Host>>,
    running: AtomicBool,
}

#[pymethods]
impl NativeWorkbench {
    #[new]
    fn new(spec_json: &str) -> PyResult<Self> {
        HostSpec::from_json(spec_json).map_err(PyValueError::new_err)?;
        Ok(Self {
            spec_json: Mutex::new(spec_json.to_owned()),
            actions: ActionQueue::default(),
            posts: Arc::new(Mutex::new(VecDeque::new())),
            datasets: Mutex::new(BTreeMap::new()),
            headless: Mutex::new(None),
            running: AtomicBool::new(false),
        })
    }

    /// The current spec as JSON. When a headless host exists, this includes the patches
    /// its last frame applied.
    fn spec_json(&self) -> String {
        {
            let headless = self.headless.lock().unwrap_or_else(|error| error.into_inner());
            if let Some(host) = headless.as_ref()
                && let Ok(json) = serde_json::to_string(host.json())
            {
                return json;
            }
        }
        self.spec_json.lock().unwrap_or_else(|error| error.into_inner()).clone()
    }

    /// Apply a patch to the stored spec (and to the headless host, when it exists).
    fn apply_patch(&self, patch_json: &str) -> PyResult<()> {
        let patch: Patch =
            serde_json::from_str(patch_json).map_err(|error| PyValueError::new_err(error.to_string()))?;
        let mut headless = self.headless.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(host) = headless.as_mut() {
            host.apply(&patch)
                .map_err(|error| PyRuntimeError::new_err(error.to_string()))?;
            let mut text = self.spec_json.lock().unwrap_or_else(|error| error.into_inner());
            *text = serde_json::to_string(host.json()).map_err(|error| PyValueError::new_err(error.to_string()))?;
            return Ok(());
        }
        drop(headless);
        let mut text = self.spec_json.lock().unwrap_or_else(|error| error.into_inner());
        let mut value: serde_json::Value =
            serde_json::from_str(&text).map_err(|error| PyValueError::new_err(error.to_string()))?;
        patch
            .apply(&mut value)
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        let spec: HostSpec = serde_json::from_value(value).map_err(|error| PyValueError::new_err(error.to_string()))?;
        // Only commit the text after both the patch and the spec validation succeeded.
        *text = serde_json::to_string(&spec).map_err(|error| PyValueError::new_err(error.to_string()))?;
        Ok(())
    }

    /// Queue a patch for the next frame. Safe from an event handler.
    fn queue_patch(&self, patch_json: &str) -> PyResult<()> {
        let patch: Patch =
            serde_json::from_str(patch_json).map_err(|error| PyValueError::new_err(error.to_string()))?;
        self.actions.push(HostAction::Patch(patch));
        Ok(())
    }

    /// Queue a toast for the next frame.
    #[pyo3(signature = (kind, title, description=None))]
    fn queue_toast(&self, kind: &str, title: &str, description: Option<String>) {
        let mut toast = ToastSpec::default();
        toast.kind = kind.to_owned();
        toast.title = title.to_owned();
        toast.description = description;
        self.actions.push(HostAction::Toast(toast));
    }

    /// Ask the window to redraw.
    fn wake(&self) {
        self.actions.push(HostAction::Repaint);
    }

    /// Ask the window to close.
    fn close(&self) {
        self.actions.push(HostAction::Close);
    }

    /// Change the window title on the next frame.
    fn set_title(&self, title: &str) {
        self.actions.push(HostAction::SetTitle(title.to_owned()));
    }

    /// Run a Python callable on the UI thread next frame. Safe from any thread.
    fn post(&self, callback: Py<PyAny>) {
        {
            let mut posts = self.posts.lock().unwrap_or_else(|error| error.into_inner());
            posts.push_back(callback);
        }
        self.wake();
    }

    /// Register a dataset from a mapping of column name to either `(dtype, bytes)` as
    /// produced by the Python layer from a NumPy array, or a Python sequence. Returns the
    /// row count.
    fn set_dataset(&self, name: &str, columns: &Bound<'_, PyDict>) -> PyResult<usize> {
        let mut built = Vec::with_capacity(columns.len());
        for (key, value) in columns.iter() {
            let column = key.extract::<String>()?;
            built.push(column_from_object(&column, &value)?);
        }
        self.store_dataset(name, Dataset::from_columns(built))
    }

    /// Register a dataset from anything implementing the Arrow PyCapsule interface
    /// (`__arrow_c_stream__`, as pandas, Polars, and PyArrow tables do, or
    /// `__arrow_c_array__`).
    fn set_arrow(&self, name: &str, value: &Bound<'_, PyAny>) -> PyResult<usize> {
        self.store_dataset(name, arrow_dataset(value)?)
    }

    /// Row count of a registered dataset.
    fn dataset_rows(&self, name: &str) -> Option<usize> {
        self.datasets
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(name)
            .map(Dataset::row_count)
    }

    /// Run a native window. `dispatcher` receives one JSON event string at a time.
    fn run(&self, py: Python<'_>, dispatcher: Py<PyAny>) -> PyResult<()> {
        let spec_json = self.spec_json();
        let datasets: Vec<(String, Dataset)> = self
            .datasets
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .iter()
            .map(|(name, dataset)| (name.clone(), dataset.clone()))
            .collect();
        let actions = self.actions.clone();
        let posts = Arc::clone(&self.posts);
        self.running.store(true, Ordering::SeqCst);
        let outcome = py.detach(move || {
            let spec = HostSpec::from_json(&spec_json).map_err(|error| error.to_string())?;
            let mut host = Host::with_actions(spec, actions).map_err(|error| error.to_string())?;
            for (name, dataset) in datasets {
                host.try_set_dataset(name, dataset).map_err(|error| error.to_string())?;
            }
            host.run_with_frame(
                move |event| {
                    Python::attach(|py| dispatch(py, dispatcher.bind(py), event));
                },
                move || {
                    Python::attach(|py| drain_posts(py, &posts));
                },
            )
            .map_err(|error| error.to_string())
        });
        self.running.store(false, Ordering::SeqCst);
        outcome.map_err(PyRuntimeError::new_err)
    }

    /// Render `frames` headless frames and return the JSON events they produced.
    ///
    /// This is the conformance and test path: no window, no display server, the same
    /// tree, patches, actions, and events as a native run.
    #[pyo3(signature = (dispatcher, frames=1))]
    fn step(&self, py: Python<'_>, dispatcher: &Bound<'_, PyAny>, frames: usize) -> PyResult<Vec<String>> {
        let mut events = Vec::new();
        let frames = frames.clamp(1, 10_000);
        for _ in 0..frames {
            py.check_signals()?;
            drain_posts(py, &self.posts);
            let produced = {
                let mut headless = self.headless.lock().unwrap_or_else(|error| error.into_inner());
                if headless.is_none() {
                    *headless = Some(self.build_host()?);
                }
                headless.as_mut().map(Host::frame).unwrap_or_default()
            };
            for event in produced {
                dispatch(py, dispatcher, &event);
                if let Ok(json) = serde_json::to_string(&event) {
                    events.push(json);
                }
            }
        }
        Ok(events)
    }

    /// The JSON Schema text for `HostSpec`.
    #[staticmethod]
    fn schema() -> String {
        serde_json::to_string_pretty(&HostSpec::schema()).unwrap_or_default()
    }

    /// The package version.
    #[staticmethod]
    fn version() -> &'static str {
        env!("CARGO_PKG_VERSION")
    }
}

impl NativeWorkbench {
    /// Keep a dataset for hosts built later and hand it to the ones already running.
    fn store_dataset(&self, name: &str, dataset: Dataset) -> PyResult<usize> {
        let rows = dataset.row_count();
        {
            let mut headless = self.headless.lock().unwrap_or_else(|error| error.into_inner());
            if let Some(host) = headless.as_mut() {
                host.try_set_dataset(name, dataset.clone())
                    .map_err(|error| PyRuntimeError::new_err(error.to_string()))?;
            }
        }
        if self.running.load(Ordering::SeqCst) {
            self.actions.push(HostAction::SetDataset {
                name: name.to_owned(),
                dataset: dataset.clone(),
            });
        }
        let mut datasets = self.datasets.lock().unwrap_or_else(|error| error.into_inner());
        datasets.insert(name.to_owned(), dataset);
        Ok(rows)
    }

    fn build_host(&self) -> PyResult<Host> {
        let text = self.spec_json.lock().unwrap_or_else(|error| error.into_inner()).clone();
        let spec = HostSpec::from_json(&text).map_err(PyRuntimeError::new_err)?;
        let mut host = Host::with_actions(spec, self.actions.clone())
            .map_err(|error| PyRuntimeError::new_err(error.to_string()))?;
        let datasets = self.datasets.lock().unwrap_or_else(|error| error.into_inner());
        for (name, dataset) in datasets.iter() {
            host.try_set_dataset(name.clone(), dataset.clone())
                .map_err(|error| PyRuntimeError::new_err(error.to_string()))?;
        }
        Ok(host)
    }
}

fn dispatch(py: Python<'_>, dispatcher: &Bound<'_, PyAny>, event: &HostEvent) {
    let Ok(json) = serde_json::to_string(event) else {
        return;
    };
    if let Err(error) = dispatcher.call1((json,)) {
        error.print(py);
    }
}

fn drain_posts(py: Python<'_>, posts: &Arc<Mutex<VecDeque<Py<PyAny>>>>) {
    // Drain one snapshot only: a callback that posts itself must not keep this frame
    // alive forever. The remainder runs on the next frame.
    let callbacks = {
        let mut posts = posts.lock().unwrap_or_else(|error| error.into_inner());
        let take = posts.len().min(256);
        posts.drain(..take).collect::<Vec<_>>()
    };
    for callback in callbacks {
        if let Err(error) = callback.call0(py) {
            error.print(py);
        }
    }
}

fn arrow_dataset(value: &Bound<'_, PyAny>) -> PyResult<Dataset> {
    if let Ok(method) = value.getattr("__arrow_c_stream__") {
        let capsule = method.call0()?;
        let capsule = capsule
            .cast::<PyCapsule>()
            .map_err(|_| PyValueError::new_err("__arrow_c_stream__ did not return a capsule"))?;
        let pointer = capsule
            .pointer_checked(Some(c"arrow_array_stream"))
            .map_err(|error| PyValueError::new_err(format!("invalid Arrow stream capsule: {error}")))?;
        if !(pointer.as_ptr() as usize).is_multiple_of(std::mem::align_of::<FFI_ArrowArrayStream>()) {
            return Err(PyValueError::new_err("Arrow stream pointer is not aligned"));
        }
        let mut pointer = pointer.cast::<FFI_ArrowArrayStream>();
        if unsafe { pointer.as_ref() }.get_next().is_none() {
            return Err(PyValueError::new_err("Arrow stream has no get_next callback"));
        }
        // SAFETY: the capsule owns a valid ArrowArrayStream; ownership moves into the reader.
        let mut reader = unsafe { RecordBatchStreamReader::from_raw(pointer.as_mut()) }
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        let schema = reader.schema();
        let mut batches = Vec::new();
        let mut rows = 0usize;
        let mut bytes = 0usize;
        for batch in reader.by_ref() {
            let batch = batch.map_err(|error| PyValueError::new_err(error.to_string()))?;
            rows = rows.saturating_add(batch.num_rows());
            bytes = bytes.saturating_add(batch.get_array_memory_size());
            if rows > MAX_ARROW_ROWS || bytes > MAX_ARROW_BYTES || batches.len() >= MAX_ARROW_BATCHES {
                return Err(PyValueError::new_err("Arrow stream exceeds the import limits"));
            }
            batches.push(batch);
        }
        if batches.is_empty() {
            return Err(PyValueError::new_err("empty Arrow stream"));
        }
        let batch = if batches.len() == 1 {
            batches
                .into_iter()
                .next()
                .ok_or_else(|| PyValueError::new_err("empty Arrow stream"))?
        } else {
            arrow::compute::concat_batches(&schema, &batches)
                .map_err(|error| PyValueError::new_err(error.to_string()))?
        };
        return dataset_from_batch(&batch).map_err(|error| PyValueError::new_err(error.to_string()));
    }
    let method = value
        .getattr("__arrow_c_array__")
        .map_err(|_| PyValueError::new_err("object has neither __arrow_c_stream__ nor __arrow_c_array__"))?;
    let pair = method.call0()?;
    let pair = pair
        .cast::<PyTuple>()
        .map_err(|_| PyValueError::new_err("__arrow_c_array__ did not return a tuple"))?;
    if pair.len() != 2 {
        return Err(PyValueError::new_err("__arrow_c_array__ must return (schema, array)"));
    }
    let schema_capsule = pair
        .get_item(0)?
        .cast::<PyCapsule>()
        .map_err(|_| PyValueError::new_err("Arrow schema is not a capsule"))?
        .clone();
    let array_capsule = pair
        .get_item(1)?
        .cast::<PyCapsule>()
        .map_err(|_| PyValueError::new_err("Arrow array is not a capsule"))?
        .clone();
    let schema_pointer = schema_capsule
        .pointer_checked(Some(c"arrow_schema"))
        .map_err(|error| PyValueError::new_err(format!("invalid Arrow schema capsule: {error}")))?;
    let array_pointer = array_capsule
        .pointer_checked(Some(c"arrow_array"))
        .map_err(|error| PyValueError::new_err(format!("invalid Arrow array capsule: {error}")))?;
    // SAFETY: both capsules follow the Arrow C data interface and remain alive until after
    // `from_ffi` has imported the buffers. Moving the structs out and replacing them with
    // empty structs transfers release ownership exactly once.
    let (array, schema) = unsafe {
        let array = array_pointer.cast::<FFI_ArrowArray>().as_ptr();
        let schema = schema_pointer.cast::<FFI_ArrowSchema>().as_ptr();
        if !(array as usize).is_multiple_of(std::mem::align_of::<FFI_ArrowArray>())
            || !(schema as usize).is_multiple_of(std::mem::align_of::<FFI_ArrowSchema>())
        {
            return Err(PyValueError::new_err("Arrow array or schema is not aligned"));
        }
        if (*array).release().is_none() || (*schema).release().is_none() {
            return Err(PyValueError::new_err("Arrow array or schema has no release callback"));
        }
        let array_value = std::ptr::replace(array, FFI_ArrowArray::empty());
        let schema_value = std::ptr::replace(schema, FFI_ArrowSchema::empty());
        (array_value, schema_value)
    };
    let data =
        unsafe { arrow::ffi::from_ffi(array, &schema) }.map_err(|error| PyValueError::new_err(error.to_string()))?;
    if data.len() > MAX_ARROW_ROWS || data.get_array_memory_size() > MAX_ARROW_BYTES {
        return Err(PyValueError::new_err("Arrow array exceeds the import limits"));
    }
    let batch = if matches!(data.data_type(), DataType::Struct(_)) {
        let array = StructArray::from(data);
        let fields = array
            .fields()
            .iter()
            .map(|field| field.as_ref().clone())
            .collect::<Vec<_>>();
        let schema = Arc::new(Schema::new(fields));
        RecordBatch::try_new(schema, array.columns().to_vec())
            .map_err(|error| PyValueError::new_err(error.to_string()))?
    } else {
        let array = make_array(data);
        let field = Field::new("value", array.data_type().clone(), true);
        RecordBatch::try_new(Arc::new(Schema::new(vec![field])), vec![array])
            .map_err(|error| PyValueError::new_err(error.to_string()))?
    };
    dataset_from_batch(&batch).map_err(|error| PyValueError::new_err(error.to_string()))
}

/// Render a declarative plot spec without a window.
///
/// `format` is `"png"` or `"svg"`; SVG bytes are UTF-8 text.
#[pyfunction]
#[pyo3(signature = (spec_json, format = "png"))]
fn render_plot(py: Python<'_>, spec_json: &str, format: &str) -> PyResult<Py<PyBytes>> {
    let spec: PlotSpec = serde_json::from_str(spec_json).map_err(|error| PyValueError::new_err(error.to_string()))?;
    let format = match format {
        "png" => Format::Png,
        "svg" => Format::Svg,
        other => {
            return Err(PyValueError::new_err(format!(
                "unknown format `{other}`; use png or svg"
            )));
        }
    };
    let bytes = crisol_plot_render::render(&spec, format).map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(PyBytes::new(py, &bytes).unbind())
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<NativeWorkbench>()?;
    module.add_function(wrap_pyfunction!(render_plot, module)?)?;
    module.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
