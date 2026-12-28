//! The status ping decision as a plain struct, for plugins that set a few fields of the server list
//! entry. The decision types of each world are generated into their own module. Thus the macro
//! builds the struct and its conversion for the module that the plugin uses.

/// Defines `PingDecision`, `ping_requests` and `ping_batch` for the world
/// module `$m` of this crate, such as `logging_plugin`.
///
/// `PingDecision` has one `Option` for each field of the ping. A field that is set becomes a `set`
/// decision (an `add` for each line of the sample).
#[macro_export]
macro_rules! ping_decisions {
    ($m:ident) => {
        /// The fields of the server list entry that a plugin sets.
        #[derive(Clone, Default)]
        pub struct PingDecision {
            /// The description.
            pub motd: Option<$crate::guest::__alloc::vec::Vec<$crate::guest::$m::orewyn::status::ping::Span>>,
            /// The version text.
            pub version_name: Option<$crate::guest::__alloc::string::String>,
            /// The protocol number.
            pub protocol: Option<i32>,
            /// The online count.
            pub online: Option<u32>,
            /// The max count.
            pub max: Option<u32>,
            /// The hover list.
            pub sample:
                Option<$crate::guest::__alloc::vec::Vec<$crate::guest::$m::orewyn::status::ping::SampleEntry>>,
            /// The icon.
            pub favicon: Option<$crate::guest::__alloc::vec::Vec<u8>>,
        }

        impl PingDecision {
            /// The decision that sets the description to `text`, with no color and no style.
            #[must_use]
            pub fn motd(text: impl Into<$crate::guest::__alloc::string::String>) -> Self {
                let span = $crate::guest::$m::orewyn::status::ping::Span {
                    text: text.into(),
                    color: None,
                    style: 0,
                    extra: None,
                };
                Self {
                    motd: Some($crate::guest::__alloc::vec![span]),
                    ..Self::default()
                }
            }

            /// The decisions that set the fields of this struct.
            pub fn decisions(
                &self,
            ) -> $crate::guest::__alloc::vec::Vec<$crate::guest::$m::orewyn::plugin::types::Decision> {
                use $crate::guest::$m::orewyn::plugin::types::{Decision, Op, Value};
                let set = |field: &str, v: Value| Decision {
                    field: field.into(),
                    op: Op::Set(v),
                };
                let mut out = $crate::guest::__alloc::vec::Vec::new();
                if let Some(v) = &self.motd {
                    out.push(set("motd", Value::Text(v.clone())));
                }
                if let Some(v) = &self.version_name {
                    out.push(set("version-name", Value::Str(v.clone())));
                }
                if let Some(v) = self.protocol {
                    out.push(set("protocol", Value::Int(i64::from(v))));
                }
                if let Some(v) = self.online {
                    out.push(set("online", Value::Int(i64::from(v))));
                }
                if let Some(v) = self.max {
                    out.push(set("max", Value::Int(i64::from(v))));
                }
                for e in self.sample.iter().flatten() {
                    out.push(Decision {
                        field: "sample".into(),
                        op: Op::Add(Value::Entry(e.clone())),
                    });
                }
                if let Some(v) = &self.favicon {
                    out.push(set("favicon", Value::Bytes(v.clone())));
                }
                out
            }
        }

        /// The status requests of this call, in order.
        pub fn ping_requests(
            input: &$crate::guest::$m::exports::orewyn::plugin::entry::TickInput,
        ) -> $crate::guest::__alloc::vec::Vec<&$crate::guest::$m::orewyn::status::ping::PingRequest> {
            use $crate::guest::$m::orewyn::plugin::types::Body;
            input
                .decide
                .iter()
                .filter(|b| b.event == "orewyn:status/ping")
                .flat_map(|b| &b.items)
                .filter_map(|i| match &i.body {
                    Body::Ping(r) => Some(r),
                    _ => None,
                })
                .collect()
        }

        /// One decision of `f` for each status request of the call.
        pub fn ping_batch(
            input: &$crate::guest::$m::exports::orewyn::plugin::entry::TickInput,
            mut f: impl FnMut(&$crate::guest::$m::orewyn::status::ping::PingRequest) -> PingDecision,
        ) -> $crate::guest::__alloc::vec::Vec<$crate::guest::$m::orewyn::plugin::types::BatchDecisions> {
            use $crate::guest::$m::orewyn::plugin::types::{BatchDecisions, ItemDecisions};
            let items: $crate::guest::__alloc::vec::Vec<_> = ping_requests(input)
                .into_iter()
                .map(|r| ItemDecisions {
                    decisions: f(r).decisions(),
                })
                .collect();
            if items.is_empty() {
                return $crate::guest::__alloc::vec::Vec::new();
            }
            $crate::guest::__alloc::vec![BatchDecisions {
                event: "orewyn:status/ping".into(),
                items,
            }]
        }
    };
}
