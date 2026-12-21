//! The `PanelQuotes` window-half service: registers a plugin panel's quote target (for example a
//! `/btw` sidechat tab) and exposes its pending quotes to the plugin. The host quote editor,
//! toolbar and cards own the actual draft state; this service lists and drains it.

use std::rc::Rc;

use opencode_plugin_runtime::bindings::{Encoded, services::panel_quotes as binding};
use opencode_plugin_spec as spec;

use super::{HostCtx, JsResult, lazy_signals, spec_half, with_app};
use crate::plugin_host::cx::{self, Dep, Request};

struct PanelQuotesHost {
    plugin: Rc<str>,
}

fn quote(item: crate::quote::PanelQuoteItem) -> spec::PanelQuote {
    spec::PanelQuote { text: item.text, comment: item.comment }
}

impl binding::Service for PanelQuotesHost {
    fn register(
        &self,
        _ctx: &mut HostCtx<'_>,
        target: String,
        session: String,
        panel: String,
        instance: Option<String>,
    ) -> JsResult<()> {
        cx::ask(&self.plugin, Request::PanelQuoteRegister { target, session, panel, instance });
        Ok(())
    }

    fn remove(&self, _ctx: &mut HostCtx<'_>, target: String) -> JsResult<()> {
        cx::ask(&self.plugin, Request::PanelQuoteRemove { target });
        Ok(())
    }

    fn set_busy(&self, _ctx: &mut HostCtx<'_>, target: String, busy: bool) -> JsResult<()> {
        cx::ask(&self.plugin, Request::PanelQuoteBusy { target, busy });
        Ok(())
    }

    fn list(&self, _ctx: &mut HostCtx<'_>, target: String) -> JsResult<Encoded<Vec<spec::PanelQuote>>> {
        cx::read(Dep::PanelQuotes(target.clone()));
        let items = with_app("PanelQuotes.List", |app| {
            Ok(crate::quote::panel_quotes_list(app, &target).into_iter().map(quote).collect::<Vec<_>>())
        })?;
        Ok(items.into())
    }

    fn revision(&self, _ctx: &mut HostCtx<'_>, target: String) -> JsResult<f64> {
        cx::read(Dep::PanelQuotes(target.clone()));
        with_app("PanelQuotes.Revision", |app| {
            Ok(crate::quote::panel_quotes_version(app, &target) as f64)
        })
    }

    fn restore(&self, _ctx: &mut HostCtx<'_>, target: String, quotes: Vec<spec::PanelQuote>) -> JsResult<()> {
        let items = quotes
            .into_iter()
            .map(|q| crate::quote::PanelQuoteItem { text: q.text, comment: q.comment })
            .collect();
        cx::ask(&self.plugin, Request::PanelQuoteRestore { target, quotes: items });
        Ok(())
    }

    fn drain(&self, _ctx: &mut HostCtx<'_>, target: String) -> JsResult<Encoded<Vec<spec::PanelQuote>>> {
        cx::read(Dep::PanelQuotes(target.clone()));
        let items = with_app("PanelQuotes.Drain", |app| {
            let items = crate::quote::panel_quotes_snapshot(app, &target);
            cx::ask(&self.plugin, Request::PanelQuoteDrain { target: target.clone() });
            Ok(items.into_iter().map(quote).collect::<Vec<_>>())
        })?;
        Ok(items.into())
    }

    fn take_send(&self, _ctx: &mut HostCtx<'_>, target: String) -> JsResult<Encoded<Vec<spec::PanelQuote>>> {
        cx::read(Dep::PanelQuotes(target.clone()));
        let items = with_app("PanelQuotes.TakeSend", |app| {
            let items = crate::quote::panel_pending_send(app, &target);
            if !items.is_empty() {
                cx::ask(&self.plugin, Request::PanelQuoteTakeSend { target: target.clone() });
            }
            Ok(items.into_iter().map(quote).collect::<Vec<_>>())
        })?;
        Ok(items.into())
    }
}

/// Builds the `PanelQuotes` JS service object.
pub fn build(ctx: &mut HostCtx<'_>, vmx: &Rc<super::Vmx>, obj: super::Val) -> JsResult<()> {
    binding::register(
        ctx,
        obj,
        spec_half(vmx.half.kind),
        Rc::new(PanelQuotesHost { plugin: vmx.half.id.clone() }),
    )?;
    lazy_signals(ctx, vmx, obj, binding::SERVICE, binding::SIGNALS)
}
