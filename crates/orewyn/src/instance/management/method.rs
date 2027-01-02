//! What one method of the table is, and the macros that make its rows.

use std::pin::Pin;

use crate::net::jsonrpc::RpcError;
use serde_json::Value;

use super::Links;
use super::schema::Schema;

pub(super) type Reply<'a> = Pin<Box<dyn Future<Output = Result<Value, RpcError>> + Send + 'a>>;

/// One method.
pub(super) struct Method {
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) param: Option<(&'static str, Schema)>,
    pub(super) result: (&'static str, Schema),
    pub(super) handler: for<'a> fn(&'a Links, Option<Value>) -> Reply<'a>,
}

/// The namespace of a row: `minecraft`, or `orewyn` for a method that vanilla
/// does not have.
macro_rules! namespace {
    () => {
        "minecraft:"
    };
    (orewyn) => {
        "orewyn:"
    };
}

/// A row of the table: the name without its namespace, the description, the
/// parameter, the result and the handler, with the values of vanilla. A row of
/// Orewyn's own starts with `@orewyn`.
macro_rules! methods {
    ($(
        $(@ $own:ident)? $name:literal $description:literal
        $param:expr => $result:literal $type:expr,
        $handler:expr;
    )+) => {
        /// Every method that this build serves.
        pub(super) const METHODS: &[Method] = &[$(
            Method {
                name: concat!(namespace!($($own)?), $name),
                description: $description,
                param: $param,
                result: ($result, $type),
                handler: $handler,
            },
        )+];
    };
}

/// The handlers of a setting: read and set.
macro_rules! get {
    ($name:ident) => {
        |links, _| Box::pin(settings::get(links, SettingName::$name))
    };
}

macro_rules! set {
    ($name:ident) => {
        |links, param| Box::pin(settings::set(links, SettingName::$name, param))
    };
}

/// The handler of one verb on one list.
macro_rules! list {
    ($list:ident, $verb:ident) => {
        |links, param| Box::pin(lists::$list(&links.kernel, Verb::$verb, param))
    };
}
