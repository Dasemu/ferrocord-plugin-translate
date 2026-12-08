//! Loads the built `.wasm` in wasmi with a tiny fake host and drives the
//! real hooks: Translate action -> http_fetch -> http_response -> decorate.
//!
//! Skipped when the wasm is not built, unless `FERROCORD_EXPECT_WASM=1`
//! (build first: `./build.sh`, or `cargo build --release --target wasm32-unknown-unknown`).

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use ferrocord_plugin_sdk::abi::{
    self, ActionInput, CommandInput, DecorateReq, DecorationKind, HttpRequest, HttpResponse,
    KeyReq, KvSetReq, LoadInfo, MessageInfo, SettingValue, TextReq, hook, op,
};
use wasmi::{Caller, Config, Engine, Extern, Linker, Memory, Module, Store, TypedFunc};

#[derive(Default)]
struct Host {
    settings: BTreeMap<String, SettingValue>,
    kv: HashMap<String, Vec<u8>>,
    calls: Vec<(i32, Vec<u8>)>,
    pending: Vec<u8>,
}

fn wasm_path() -> PathBuf {
    if let Ok(p) = std::env::var("PLUGIN_WASM") {
        return p.into();
    }
    let target = std::env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".into());
    PathBuf::from(target).join("wasm32-unknown-unknown/release/ferrocord_plugin_translate.wasm")
}

struct Plugin {
    store: Store<Host>,
    alloc: TypedFunc<i32, i32>,
    call: TypedFunc<(i32, i32, i32), i64>,
    memory: Memory,
}

fn load() -> Option<Plugin> {
    let path = wasm_path();
    let Ok(bytes) = std::fs::read(&path) else {
        assert!(
            std::env::var("FERROCORD_EXPECT_WASM").is_err(),
            "{} not built",
            path.display()
        );
        eprintln!("skipping: {} not built", path.display());
        return None;
    };
    assert!(bytes.len() < 8 << 20, "plugin.wasm over the 8 MiB limit");
    let mut c = Config::default();
    c.consume_fuel(true);
    let engine = Engine::new(&c);
    let module = Module::new(&engine, &bytes).expect("valid module");
    let mut linker = Linker::<Host>::new(&engine);
    linker
        .func_wrap(
            "ferrocord",
            "host_call",
            |mut caller: Caller<'_, Host>, o: i32, ptr: i32, len: i32| -> i32 {
                let mem = caller
                    .get_export("memory")
                    .and_then(Extern::into_memory)
                    .unwrap();
                let (data, h) = mem.data_and_store_mut(&mut caller);
                let input = data[ptr as usize..(ptr + len) as usize].to_vec();
                h.calls.push((o, input.clone()));
                let out: Vec<u8> = match o {
                    op::GET_SETTING => {
                        let k: KeyReq = abi::decode(&input).unwrap();
                        abi::encode(&h.settings.get(&k.key)).unwrap()
                    }
                    op::KV_GET => {
                        let k: KeyReq = abi::decode(&input).unwrap();
                        abi::encode(&h.kv.get(&k.key).map(|v| serde_bytes::Bytes::new(v))).unwrap()
                    }
                    op::KV_SET => {
                        let r: KvSetReq = abi::decode(&input).unwrap();
                        h.kv.insert(r.key, r.value);
                        Vec::new()
                    }
                    op::KV_DELETE => {
                        let k: KeyReq = abi::decode(&input).unwrap();
                        h.kv.remove(&k.key);
                        Vec::new()
                    }
                    op::HTTP_FETCH => abi::encode(&7u64).unwrap(),
                    _ => Vec::new(),
                };
                h.pending = out;
                h.pending.len() as i32
            },
        )
        .unwrap();
    linker
        .func_wrap(
            "ferrocord",
            "host_take",
            |mut caller: Caller<'_, Host>, ptr: i32, len: i32| -> i32 {
                let mem = caller
                    .get_export("memory")
                    .and_then(Extern::into_memory)
                    .unwrap();
                let (data, h) = mem.data_and_store_mut(&mut caller);
                let n = (len as usize).min(h.pending.len());
                data[ptr as usize..ptr as usize + n].copy_from_slice(&h.pending[..n]);
                h.pending.clear();
                n as i32
            },
        )
        .unwrap();
    let mut store = Store::new(&engine, Host::default());
    store.set_fuel(50_000_000).unwrap();
    let inst = linker
        .instantiate_and_start(&mut store, &module)
        .expect("instantiates");
    let version: TypedFunc<(), i32> = inst.get_typed_func(&store, "fc_abi_version").unwrap();
    assert_eq!(version.call(&mut store, ()).unwrap(), 1);
    let alloc = inst.get_typed_func(&store, "fc_alloc").unwrap();
    let call = inst.get_typed_func(&store, "fc_call").unwrap();
    let memory = inst.get_memory(&store, "memory").unwrap();
    Some(Plugin {
        store,
        alloc,
        call,
        memory,
    })
}

impl Plugin {
    fn hook<T: serde::Serialize>(&mut self, id: i32, payload: &T) {
        let b = abi::encode(payload).unwrap();
        self.store.data_mut().calls.clear();
        self.store.set_fuel(100_000_000).unwrap();
        let ptr = self.alloc.call(&mut self.store, b.len() as i32).unwrap();
        self.memory
            .write(&mut self.store, ptr as usize, &b)
            .unwrap();
        self.call
            .call(&mut self.store, (id, ptr, b.len() as i32))
            .unwrap();
    }

    fn take(&self, o: i32) -> Vec<Vec<u8>> {
        let calls = &self.store.data().calls;
        calls
            .iter()
            .filter(|(c, _)| *c == o)
            .map(|(_, b)| b.clone())
            .collect()
    }
}

fn message() -> MessageInfo {
    MessageInfo {
        id: 42,
        channel_id: 1,
        content: "Hello there".into(),
        author_name: "Ann".into(),
        ..Default::default()
    }
}

#[test]
fn translate_action_end_to_end() {
    let Some(mut p) = load() else { return };
    p.hook(
        hook::LOAD,
        &LoadInfo {
            api_version: 1,
            plugin_id: "translate".into(),
            locale: "es".into(),
            ..Default::default()
        },
    );
    // Only the old plain-text key is set: it is still used.
    p.store
        .data_mut()
        .settings
        .insert("api_key".into(), SettingValue::Str("k3y".into()));
    p.store
        .data_mut()
        .settings
        .insert("target_language".into(), SettingValue::Str("auto".into()));
    p.take(op::GET_SETTING);

    p.hook(
        hook::ACTION,
        &ActionInput {
            action: "translate".into(),
            message: message(),
        },
    );
    let fetches = p.take(op::HTTP_FETCH);
    assert_eq!(fetches.len(), 1);
    let req: HttpRequest = abi::decode(&fetches[0]).unwrap();
    assert_eq!(req.method, "POST");
    assert_eq!(req.url, "https://libretranslate.com/translate");
    let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
    assert_eq!(
        (
            body["q"].as_str(),
            body["target"].as_str(),
            body["api_key"].as_str()
        ),
        (Some("Hello there"), Some("es"), Some("k3y"))
    );

    p.hook(
        hook::HTTP_RESPONSE,
        &HttpResponse {
            request_id: 7,
            status: 200,
            body:
                br#"{"detectedLanguage":{"confidence":90,"language":"en"},"translatedText":"Hola"}"#
                    .to_vec(),
            error: None,
        },
    );
    let dec: DecorateReq = abi::decode(&p.take(op::DECORATE)[0]).unwrap();
    assert_eq!(dec.message_id, 42);
    assert!(dec.persist, "notes survive restarts");
    assert_eq!(dec.decorations[0].kind, DecorationKind::Line);
    assert_eq!(dec.decorations[0].text, "Hola");
    assert_eq!(
        dec.decorations[0].tooltip.as_deref(),
        Some("Traducido EN → ES")
    );
    assert_eq!(dec.decorations[1].text, "EN → ES");
    assert!(p.store.data().kv.contains_key("m42"), "cached");

    // Second click: served from the cache, no network.
    p.hook(
        hook::ACTION,
        &ActionInput {
            action: "translate".into(),
            message: message(),
        },
    );
    assert!(p.take(op::HTTP_FETCH).is_empty());

    // Copy translation uses the cache too.
    p.hook(
        hook::ACTION,
        &ActionInput {
            action: "copy-translation".into(),
            message: message(),
        },
    );
    let clip: TextReq = abi::decode(&p.take(op::CLIPBOARD_WRITE)[0]).unwrap();
    assert_eq!(clip.text, "Hola");
    assert_eq!(
        abi::decode::<TextReq>(&p.take(op::TOAST)[0]).unwrap().text,
        "Traducción copiada."
    );

    // Clearing the notes: menu action and `/tr clear`.
    p.hook(
        hook::ACTION,
        &ActionInput {
            action: "clear-translations".into(),
            message: message(),
        },
    );
    assert_eq!(p.take(op::CLEAR_DECORATIONS).len(), 1);
    p.hook(
        hook::COMMAND,
        &CommandInput {
            name: "tr".into(),
            args: " Clear ".into(),
            ..Default::default()
        },
    );
    assert_eq!(p.take(op::CLEAR_DECORATIONS).len(), 1);
    assert!(p.take(op::HTTP_FETCH).is_empty());
}

#[test]
fn default_target_follows_the_locale_and_the_secret_wins() {
    let Some(mut p) = load() else { return };
    p.hook(
        hook::LOAD,
        &LoadInfo {
            api_version: 1,
            locale: "en".into(),
            ..Default::default()
        },
    );
    let settings = &mut p.store.data_mut().settings;
    settings.insert("api_key".into(), SettingValue::Str("old".into()));
    settings.insert("api_secret".into(), SettingValue::Str("new".into()));
    p.hook(
        hook::ACTION,
        &ActionInput {
            action: "translate".into(),
            message: message(),
        },
    );
    let req: HttpRequest = abi::decode(&p.take(op::HTTP_FETCH)[0]).unwrap();
    let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
    assert_eq!(
        (body["target"].as_str(), body["api_key"].as_str()),
        (Some("en"), Some("new"))
    );
    // An explicit choice beats the locale.
    p.store
        .data_mut()
        .settings
        .insert("target_language".into(), SettingValue::Str("fr".into()));
    p.hook(
        hook::ACTION,
        &ActionInput {
            action: "translate".into(),
            message: MessageInfo {
                id: 43,
                ..message()
            },
        },
    );
    let req: HttpRequest = abi::decode(&p.take(op::HTTP_FETCH)[0]).unwrap();
    let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
    assert_eq!(body["target"].as_str(), Some("fr"));
}

#[test]
fn tr_command_inserts_and_errors_toast() {
    let Some(mut p) = load() else { return };
    p.hook(
        hook::COMMAND,
        &CommandInput {
            name: "tr".into(),
            args: "fr good morning".into(),
            ..Default::default()
        },
    );
    let req: HttpRequest = abi::decode(&p.take(op::HTTP_FETCH)[0]).unwrap();
    let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
    assert_eq!(
        (body["q"].as_str(), body["target"].as_str()),
        (Some("good morning"), Some("fr"))
    );
    let mk = |status, body: &[u8]| HttpResponse {
        request_id: 7,
        status,
        body: body.to_vec(),
        error: None,
    };
    p.hook(
        hook::HTTP_RESPONSE,
        &mk(200, br#"{"translatedText":"bonjour"}"#),
    );
    let ins: TextReq = abi::decode(&p.take(op::COMPOSER_INSERT)[0]).unwrap();
    assert_eq!(ins.text, "bonjour");
    assert!(p.take(op::HTTP_FETCH).is_empty() && p.take(op::DECORATE).is_empty());

    // Rate limit -> toast, nothing inserted.
    p.hook(
        hook::COMMAND,
        &CommandInput {
            name: "tr".into(),
            args: "fr hi".into(),
            ..Default::default()
        },
    );
    p.take(op::HTTP_FETCH);
    p.hook(hook::HTTP_RESPONSE, &mk(429, b"Slowdown"));
    let toast: TextReq = abi::decode(&p.take(op::TOAST)[0]).unwrap();
    assert!(toast.text.contains("rate limiting"));
    assert!(p.take(op::COMPOSER_INSERT).is_empty());

    // Bad usage -> toast, no request.
    p.hook(
        hook::COMMAND,
        &CommandInput {
            name: "tr".into(),
            args: "fr".into(),
            ..Default::default()
        },
    );
    assert!(p.take(op::HTTP_FETCH).is_empty());
    assert_eq!(p.take(op::TOAST).len(), 1);
}
