//! The registry: a caller cannot tell a native provider from a dynamic one.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use orewyn_contracts::contracts::generated::test_greeter_api::{self as greeter, GreeterApi};
use orewyn_contracts::contracts::{
    ContractError, DynContract, Handle, HandleCheck, Registry, RegistryError, Value,
};

/// Handle 1/0 is live; every other handle is stale.
struct OneLive;

impl HandleCheck for OneLive {
    fn is_valid(&self, h: Handle) -> bool {
        h == LIVE
    }
}

const LIVE: Handle = Handle {
    slot: 1,
    generation: 0,
};

/// A native provider.
struct Native(AtomicU32);

impl GreeterApi for Native {
    fn greet(&self, who: Handle, greeting: String) -> Result<String, ContractError> {
        Ok(format!("{greeting}, player {}", who.slot))
    }

    fn count(&self) -> Result<u32, ContractError> {
        Ok(self.0.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

/// A provider that only answers dynamic values, as a WebAssembly plugin does.
struct Dynamic(AtomicU32);

impl DynContract for Dynamic {
    fn call(&self, function: &str, args: Vec<Value>) -> Result<Value, ContractError> {
        match (function, args.as_slice()) {
            ("greet", [Value::Handle(h), Value::Str(g)]) => {
                Ok(Value::Str(format!("{g}, player {}", h.slot)))
            }
            ("count", []) => Ok(Value::U32(self.0.fetch_add(1, Ordering::Relaxed) + 1)),
            _ => Err(ContractError::Failed("no such function".to_owned())),
        }
    }
}

fn registry() -> Registry {
    Registry::new(Arc::new(OneLive))
}

fn exercise(reg: &Registry) {
    let api = greeter::get(reg).unwrap();
    assert_eq!(api.greet(LIVE, "hi".to_owned()).unwrap(), "hi, player 1");
    assert_eq!(api.count().unwrap(), 1);
    assert_eq!(api.count().unwrap(), 2);
    let stale = Handle {
        slot: 1,
        generation: 9,
    };
    assert_eq!(
        api.greet(stale, "x".to_owned()),
        Err(ContractError::InvalidHandle(stale))
    );
}

#[test]
fn a_native_and_a_dynamic_provider_behave_the_same() {
    let native = registry();
    greeter::provide(&native, "t:native", Arc::new(Native(AtomicU32::new(0)))).unwrap();
    exercise(&native);
    let dynamic = registry();
    greeter::provide_dynamic(&dynamic, "t:wasm", Arc::new(Dynamic(AtomicU32::new(0)))).unwrap();
    exercise(&dynamic);
}

#[test]
fn a_dynamic_caller_gets_the_same_answers_and_the_same_handle_check() {
    let reg = registry();
    greeter::provide(&reg, "t:native", Arc::new(Native(AtomicU32::new(0)))).unwrap();
    let call = reg.dynamic("test:greeter/api").unwrap();
    let ok = call
        .call(
            "greet",
            vec![Value::Handle(LIVE), Value::Str("hey".to_owned())],
        )
        .unwrap();
    assert_eq!(ok, Value::Str("hey, player 1".to_owned()));
    let stale = Handle {
        slot: 7,
        generation: 0,
    };
    assert_eq!(
        call.call(
            "greet",
            vec![Value::Handle(stale), Value::Str("x".to_owned())]
        ),
        Err(ContractError::InvalidHandle(stale))
    );
    assert!(matches!(
        call.call("greet", vec![Value::U32(1)]),
        Err(ContractError::BadCall(_))
    ));
    assert!(matches!(
        call.call("nope", vec![]),
        Err(ContractError::BadCall(_))
    ));
}

#[test]
fn an_exclusive_contract_takes_one_provider_and_a_removed_plugin_leaves() {
    let reg = registry();
    greeter::provide(&reg, "t:a", Arc::new(Native(AtomicU32::new(0)))).unwrap();
    let err = greeter::provide(&reg, "t:b", Arc::new(Native(AtomicU32::new(0)))).unwrap_err();
    assert!(matches!(err, RegistryError::Exclusive { .. }));
    assert!(reg.provided("test:greeter/api"));
    reg.remove_plugin("t:a");
    assert!(!reg.provided("test:greeter/api"));
    assert!(greeter::get(&reg).is_none());
}

#[test]
fn a_dynamic_provider_is_found_by_contract_id() {
    let reg = registry();
    orewyn_contracts::contracts::generated::provide_dynamic(
        &reg,
        "test:greeter/api",
        "t:wasm",
        Arc::new(Dynamic(AtomicU32::new(0))),
    )
    .unwrap();
    assert_eq!(greeter::get(&reg).unwrap().count().unwrap(), 1);
    assert!(matches!(
        orewyn_contracts::contracts::generated::provide_dynamic(
            &reg,
            "no:such/contract",
            "t:x",
            Arc::new(Dynamic(AtomicU32::new(0)))
        ),
        Err(RegistryError::Unknown(_))
    ));
}
