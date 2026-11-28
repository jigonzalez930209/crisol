//! WASI preview 2 Component Model runtime, alongside the core wasmi runtime.

use std::path::Path;

use wasmtime::component::{Component, Func, Instance, Linker};
use wasmtime::{Engine, Store};

use crate::ExtensionError;

/// A loaded component extension.
pub struct ComponentRuntime {
    store: Store<()>,
    instance: Instance,
    init: Func,
    on_command: Func,
}

impl ComponentRuntime {
    /// Load a component from bytes. The component world must export `init` and
    /// `on-command` as defined in `wit/extension.wit`.
    ///
    /// # Errors
    /// When the component is invalid or misses an export.
    pub fn new(bytes: &[u8], engine: &Engine) -> Result<Self, ExtensionError> {
        let component = Component::new(engine, bytes).map_err(|error| ExtensionError::Runtime(error.to_string()))?;
        let linker = Linker::<()>::new(engine);
        let mut store = Store::new(engine, ());
        let instance = linker
            .instantiate(&mut store, &component)
            .map_err(|error| ExtensionError::Runtime(error.to_string()))?;
        let init = instance
            .get_func(&mut store, "init")
            .ok_or_else(|| ExtensionError::Runtime("the component does not export init".to_owned()))?;
        let on_command = instance
            .get_func(&mut store, "on-command")
            .ok_or_else(|| ExtensionError::Runtime("the component does not export on-command".to_owned()))?;
        Ok(Self {
            store,
            instance,
            init,
            on_command,
        })
    }

    /// Load a component from a file.
    ///
    /// # Errors
    /// When the file cannot be read or the component is invalid.
    pub fn open(path: impl AsRef<Path>, engine: &Engine) -> Result<Self, ExtensionError> {
        let bytes = std::fs::read(path).map_err(|error| ExtensionError::Io(error.to_string()))?;
        Self::new(&bytes, engine)
    }

    /// Run the component's `init` export.
    ///
    /// # Errors
    /// When the component traps or returns a nonzero code.
    pub fn init(&mut self) -> Result<(), ExtensionError> {
        let mut results = [wasmtime::component::Val::S32(0)];
        self.init
            .call(&mut self.store, &[], &mut results)
            .map_err(|error| ExtensionError::Runtime(error.to_string()))?;
        match results[0] {
            wasmtime::component::Val::S32(0) => Ok(()),
            wasmtime::component::Val::S32(code) => Err(ExtensionError::Init(code)),
            _ => Err(ExtensionError::Runtime("init returned a non-s32 value".to_owned())),
        }
    }

    /// Run the component's `on-command` export.
    ///
    /// # Errors
    /// When the component traps.
    pub fn on_command(&mut self, id: &str) -> Result<i32, ExtensionError> {
        let mut results = [wasmtime::component::Val::S32(0)];
        self.on_command
            .call(
                &mut self.store,
                &[wasmtime::component::Val::String(id.to_owned())],
                &mut results,
            )
            .map_err(|error| ExtensionError::Runtime(error.to_string()))?;
        match results[0] {
            wasmtime::component::Val::S32(code) => Ok(code),
            _ => Err(ExtensionError::Runtime(
                "on-command returned a non-s32 value".to_owned(),
            )),
        }
    }

    /// The instance handle, for host imports added by an application.
    pub fn instance(&self) -> &Instance {
        &self.instance
    }

    /// A new engine with component-model defaults.
    pub fn engine() -> Engine {
        Engine::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_component_is_rejected() {
        let engine = ComponentRuntime::engine();
        assert!(ComponentRuntime::new(b"not a component", &engine).is_err());
    }
}
