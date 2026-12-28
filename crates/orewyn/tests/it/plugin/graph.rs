//! The start of an instance checks the dependency graph of its plugins.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::config::{Config, EventSettings};
use orewyn::kernel::PluginInstance;
use orewyn::plugin::host::{Host, Idle, NativeContext, NativePlugin};

/// A plugin that only has a manifest: a start that checks plugins never starts it.
pub(crate) struct Listed(pub(crate) &'static str);

impl NativePlugin for Listed {
    fn manifest(&self) -> &str {
        self.0
    }

    fn start(self: Box<Self>, _: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(Box::new(Idle))
    }
}

#[test]
fn a_plugin_cannot_take_the_event_of_one_that_is_off() {
    let owner = "id = \"acme:shop\"\nversion = \"1.0.0\"\n[events.defines.\"acme:shop/sale\"]\n";
    let other = "id = \"acme:zzz\"\nversion = \"1.0.0\"\n[events.defines.\"acme:shop/sale\"]\n";
    let dir = tempfile::tempdir().unwrap();
    let mut settings = Config::default().plugins;
    settings.dir = dir.path().to_owned();
    settings.toggles.insert("acme:shop".to_owned(), false);
    let natives: Vec<Box<dyn NativePlugin>> =
        vec![Box::new(Listed(owner)), Box::new(Listed(other))];
    let err = Host::check_plugins(&settings, &EventSettings::default(), natives)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("both define the event acme:shop/sale"),
        "{err}"
    );
}
