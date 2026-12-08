//! Loads the built module under wasmi with the documented limits (16 MiB,
//! transform fuel 20 M) and drives load + transform through the real ABI.
//! Skipped unless the wasm is built (`FIXEMBEDS_EXPECT_WASM=1` makes a
//! missing module a failure, as CI does).

use ferrocord_plugin_sdk::abi::{self, LoadInfo, SettingValue, TransformInput, TransformOutput};
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimitsBuilder};

fn wasm_path() -> std::path::PathBuf {
    let dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target"));
    dir.join("wasm32-unknown-unknown/release/fixembeds.wasm")
}

struct Env {
    limits: wasmi::StoreLimits,
}

fn call(
    store: &mut Store<Env>,
    inst: &wasmi::Instance,
    hook: i32,
    input: &[u8],
) -> Option<Vec<u8>> {
    let mem = inst.get_memory(&*store, "memory").unwrap();
    let alloc = inst
        .get_typed_func::<i32, i32>(&*store, "fc_alloc")
        .unwrap();
    let fc_call = inst
        .get_typed_func::<(i32, i32, i32), i64>(&*store, "fc_call")
        .unwrap();
    let ptr = alloc.call(&mut *store, input.len() as i32).unwrap();
    mem.write(&mut *store, ptr as usize, input).unwrap();
    let r = fc_call
        .call(&mut *store, (hook, ptr, input.len() as i32))
        .unwrap();
    assert_ne!(r, -1, "input not understood");
    if r == 0 {
        return None;
    }
    let (p, l) = ((r >> 32) as usize, (r & 0xffff_ffff) as usize);
    let mut out = vec![0u8; l];
    mem.read(&*store, p, &mut out).unwrap();
    Some(out)
}

#[test]
fn module_instantiates_and_transforms() {
    let path = wasm_path();
    let Ok(bytes) = std::fs::read(&path) else {
        assert!(
            std::env::var_os("FIXEMBEDS_EXPECT_WASM").is_none(),
            "{} is not built",
            path.display()
        );
        eprintln!("skipping: {} not built", path.display());
        return;
    };
    assert!(bytes.len() < 8 * 1024 * 1024);
    let mut cfg = Config::default();
    cfg.consume_fuel(true);
    let engine = Engine::new(&cfg);
    let module = Module::new(&engine, &bytes).unwrap();
    let mut store = Store::new(
        &engine,
        Env {
            limits: StoreLimitsBuilder::new()
                .memory_size(16 * 1024 * 1024)
                .memories(1)
                .build(),
        },
    );
    store.limiter(|e| &mut e.limits);
    let mut linker = <Linker<Env>>::new(&engine);
    // A transform must not need the host: every call answers "nothing".
    linker
        .func_wrap("ferrocord", "host_call", |_: i32, _: i32, _: i32| -> i32 {
            0
        })
        .unwrap();
    linker
        .func_wrap("ferrocord", "host_take", |_: i32, _: i32| -> i32 { 0 })
        .unwrap();
    store.set_fuel(50_000_000).unwrap();
    let inst = linker.instantiate_and_start(&mut store, &module).unwrap();
    let v = inst
        .get_typed_func::<(), i32>(&store, "fc_abi_version")
        .unwrap();
    assert_eq!(v.call(&mut store, ()).unwrap(), 1);

    let mut settings = std::collections::BTreeMap::new();
    settings.insert(
        "twitter_service".to_string(),
        SettingValue::Str("fixupx.com".into()),
    );
    let load = abi::encode(&LoadInfo {
        api_version: 1,
        plugin_id: "fixembeds".into(),
        settings,
        locale: "es".into(),
        ..Default::default()
    })
    .unwrap();
    assert!(call(&mut store, &inst, abi::hook::LOAD, &load).is_none());

    let before = store.get_fuel().unwrap();
    store.set_fuel(20_000_000).unwrap();
    let input = abi::encode(&TransformInput {
        channel_id: 1,
        text: "hi https://x.com/u/status/1?s=2".into(),
    })
    .unwrap();
    let out = call(&mut store, &inst, abi::hook::TRANSFORM, &input).unwrap();
    let out: TransformOutput = abi::decode(&out).unwrap();
    assert_eq!(
        out.text.as_deref(),
        Some("hi https://fixupx.com/u/status/1?s=2")
    );
    assert_eq!(
        out.notice.as_deref(),
        Some("1 enlace arreglado para la vista previa")
    );
    let used = 20_000_000 - store.get_fuel().unwrap();
    assert!(
        used < 2_000_000,
        "transform used {used} fuel (before={before})"
    );
}
