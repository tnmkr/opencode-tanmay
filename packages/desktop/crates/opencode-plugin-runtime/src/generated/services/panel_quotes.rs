//! Typed host bindings for the `PanelQuotes` service.
//! Generated from crates/opencode-plugin-spec/contract.json by `cargo run -p opencode-plugin-spec -- --write`. Do not edit.

#![forbid(unsafe_code)]
#![allow(dead_code, unused_imports)]

use std::collections::BTreeMap;
use std::rc::Rc;

use opencode_plugin_spec as spec;
use rune_psychoscript::bridge::{HostCtx, Key, Val};
use rune_psychoscript::{Data, JsResult};

use crate::bindings::{
    Bytes, EncodeVal, Encoded, HostHandle, RecordWithRaw, TypedCompleter, arg_enum, arg_opt_enum,
    arg_opt_record, arg_opt_record_with_raw, arg_opt_str_vec, arg_opt_val, arg_record_vec,
    arg_record_with_raw, arg_rest_vals, check_method_half, check_service_half,
};
use crate::generated::records;
use crate::js::{
    arg_bool, arg_bytes, arg_decode, arg_f64, arg_i64, arg_opt_bool, arg_opt_bytes,
    arg_opt_f64, arg_opt_i64, arg_opt_str, arg_opt_u64, arg_str, arg_str_vec, arg_u64,
    arg_val, async_method, method,
};

pub const SERVICE: &str = "PanelQuotes";
pub const HALVES: &[spec::Half] = &[spec::Half::Window];
pub const SIGNALS: &[&str] = &["Changed", "SendRequested"];
pub const KEY_REGISTER: Key = Key::new("Register");
pub const KEY_REMOVE: Key = Key::new("Remove");
pub const KEY_SET_BUSY: Key = Key::new("SetBusy");
pub const KEY_LIST: Key = Key::new("List");
pub const KEY_REVISION: Key = Key::new("Revision");
pub const KEY_RESTORE: Key = Key::new("Restore");
pub const KEY_DRAIN: Key = Key::new("Drain");
pub const KEY_TAKE_SEND: Key = Key::new("TakeSend");

/// Typed host implementation trait for `PanelQuotes`.
pub trait Service: 'static {
    /// Registers panel quote target `target` for the calling plugin's panel `panel` (instance `instance`) in session `session`.
    fn register(&self, ctx: &mut HostCtx<'_>, target: String, session: String, panel: String, instance: Option<String>) -> JsResult<()>;
    /// Removes panel quote target `target` and its pending quotes.
    fn remove(&self, ctx: &mut HostCtx<'_>, target: String) -> JsResult<()>;
    /// Marks the panel's chat as running so direct-send from the quote editor waits.
    fn set_busy(&self, ctx: &mut HostCtx<'_>, target: String, busy: bool) -> JsResult<()>;
    /// Lists the quotes waiting in the panel's composer.
    fn list(&self, ctx: &mut HostCtx<'_>, target: String) -> JsResult<Encoded<Vec<spec::PanelQuote>>>;
    /// A number that changes when the panel quote draft state changes (cards, comments, or the open editor).
    fn revision(&self, ctx: &mut HostCtx<'_>, target: String) -> JsResult<f64>;
    /// Replaces the panel's pending quotes with persisted `quotes` (used when the plugin restores a tab's saved draft).
    fn restore(&self, ctx: &mut HostCtx<'_>, target: String, quotes: Vec<spec::PanelQuote>) -> JsResult<()>;
    /// Returns the quotes waiting in the panel's composer (including an open editor's draft comment) and clears them.
    fn drain(&self, ctx: &mut HostCtx<'_>, target: String) -> JsResult<Encoded<Vec<spec::PanelQuote>>>;
    /// Returns and clears the quote a direct send from the editor requested.
    fn take_send(&self, ctx: &mut HostCtx<'_>, target: String) -> JsResult<Encoded<Vec<spec::PanelQuote>>>;
}

/// Registers all `PanelQuotes` methods on `obj` using static keys after checking `half`.
pub fn register<S: Service>(ctx: &mut HostCtx<'_>, obj: Val, half: spec::Half, svc: Rc<S>) -> JsResult<()> {
    check_service_half(SERVICE, HALVES, half)?;
    let svc_0 = Rc::clone(&svc);
    method(ctx, obj, KEY_REGISTER.as_str(), move |ctx, args| {
        let p0 = arg_str(ctx, args, 0)?;
        let p1 = arg_str(ctx, args, 1)?;
        let p2 = arg_str(ctx, args, 2)?;
        let p3 = arg_opt_str(ctx, args, 3)?;
        Ok(svc_0.register(ctx, p0, p1, p2, p3)?.encode_val(ctx))
    });
    let svc_1 = Rc::clone(&svc);
    method(ctx, obj, KEY_REMOVE.as_str(), move |ctx, args| {
        let p0 = arg_str(ctx, args, 0)?;
        Ok(svc_1.remove(ctx, p0)?.encode_val(ctx))
    });
    let svc_2 = Rc::clone(&svc);
    method(ctx, obj, KEY_SET_BUSY.as_str(), move |ctx, args| {
        let p0 = arg_str(ctx, args, 0)?;
        let p1 = arg_bool(args, 1)?;
        Ok(svc_2.set_busy(ctx, p0, p1)?.encode_val(ctx))
    });
    let svc_3 = Rc::clone(&svc);
    method(ctx, obj, KEY_LIST.as_str(), move |ctx, args| {
        let p0 = arg_str(ctx, args, 0)?;
        Ok(svc_3.list(ctx, p0)?.into_val(ctx))
    });
    let svc_4 = Rc::clone(&svc);
    method(ctx, obj, KEY_REVISION.as_str(), move |ctx, args| {
        let p0 = arg_str(ctx, args, 0)?;
        Ok(svc_4.revision(ctx, p0)?.encode_val(ctx))
    });
    let svc_5 = Rc::clone(&svc);
    method(ctx, obj, KEY_RESTORE.as_str(), move |ctx, args| {
        let p0 = arg_str(ctx, args, 0)?;
        let p1 = arg_record_vec::<spec::PanelQuote>(ctx, args, 1, "PanelQuote")?;
        Ok(svc_5.restore(ctx, p0, p1)?.encode_val(ctx))
    });
    let svc_6 = Rc::clone(&svc);
    method(ctx, obj, KEY_DRAIN.as_str(), move |ctx, args| {
        let p0 = arg_str(ctx, args, 0)?;
        Ok(svc_6.drain(ctx, p0)?.into_val(ctx))
    });
    method(ctx, obj, KEY_TAKE_SEND.as_str(), move |ctx, args| {
        let p0 = arg_str(ctx, args, 0)?;
        Ok(svc.take_send(ctx, p0)?.into_val(ctx))
    });
    Ok(())
}
