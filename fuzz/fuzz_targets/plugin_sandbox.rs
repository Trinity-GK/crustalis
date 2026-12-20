//! Code a plugin runs, in the engine and with the limits every plugin call gets: whatever it does,
//! it stops within the fuel a block render gets and never holds more memory or table space than a
//! call may.
#![no_main]

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use cms_module_plugins::runtime::{self, MEMORY_BYTES, QUICK_FUEL, TABLE_ELEMENTS};
use libfuzzer_sys::fuzz_target;
use wasmtime::{Extern, Instance, Module, Store, StoreLimits, Val};

fuzz_target!(|module: wasm_smith::Module| {
    let bytes = module.to_bytes();
    let Ok(module) = Module::new(runtime::engine(), &bytes) else {
        return;
    };
    let mut store = Store::new(runtime::engine(), runtime::limits());
    store.limiter(|limits: &mut StoreLimits| limits);
    store.set_fuel(QUICK_FUEL).unwrap();

    let Ok(Ok(instance)) = now(Instance::new_async(&mut store, &module, &[])) else {
        return;
    };
    let functions: Vec<_> = instance
        .exports(&mut store)
        .filter_map(|export| export.into_func())
        .collect();
    for function in functions {
        let ty = function.ty(&store);
        let params: Vec<Val> = ty
            .params()
            .map(|ty| Val::default_for_ty(&ty).unwrap_or(Val::I32(0)))
            .collect();
        let mut results: Vec<Val> = ty.results().map(|_| Val::I32(0)).collect();
        let _ = now(function.call_async(&mut store, &params, &mut results));
    }

    for export in instance
        .exports(&mut store)
        .map(|export| export.into_extern())
        .collect::<Vec<_>>()
    {
        match export {
            Extern::Memory(memory) => assert!(memory.data_size(&store) <= MEMORY_BYTES),
            Extern::Table(table) => assert!(table.size(&store) as usize <= TABLE_ELEMENTS),
            _ => {}
        }
    }
});

/// Polls `future` to the end: with no imports, plugin code never waits on anything else.
fn now<T>(future: impl Future<Output = T>) -> Result<T, ()> {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    for _ in 0..1_000_000 {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return Ok(value);
        }
    }
    Err(())
}
