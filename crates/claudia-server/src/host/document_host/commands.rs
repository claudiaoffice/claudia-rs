//! The one way of every command that is not typing (D3304): who may, the end of the window's own typing, what the command
//! does as its lowering function says, the step, and the finishing step that tells everybody.
//!
//! It is as large as its first command, the page, needs. A command so far sets values of the whole document. Those are on
//! main, wherever its user works (D3287), and no lock ever holds one. `doc/implementation-notes/e18-10-page.md` says what
//! commands that change more have to add; until then they are refused here.

use claudia_composes::TypingFailure;
use claudia_core::replication::{AllowAll, Content, Primitive, Primitives, Value};
use claudia_core::storage::Store;
use claudia_exchange::PageSetup;
use claudia_page::{page_of, set_page};

use super::sessions::refusal;
use super::{DocumentHost, EditRefusal, HostNow, HostOutput, HostParts, ShownTextChange};
use crate::host::{RequestToken, WindowEvent, WindowId};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The page of the document (protocol 4's `page`): main's, for everybody and wherever they work. Asking ends nobody's
    /// typing.
    #[must_use]
    pub fn page(&self) -> PageSetup {
        self.replica()
            .map_or_else(PageSetup::default, |replica| page_of(replica.content().registers()))
    }

    /// Makes `page` the page of the document for the request `token` of `window` (protocol 4's `set_page`).
    pub fn set_page(
        &mut self,
        window: WindowId,
        token: RequestToken,
        page: &PageSetup,
        now: HostNow,
    ) -> (Result<(), EditRefusal>, HostOutput) {
        self.command(window, token, now, |content| set_page(content.registers(), page))
    }

    /// Does the command of the request `token` of `window`: ends what the window types, so that the command sees every word,
    /// and makes a step of what `lower` makes of the document, or none when that is nothing. It is answered once stored, the
    /// events first.
    pub(super) fn command(
        &mut self,
        window: WindowId,
        token: RequestToken,
        now: HostNow,
        lower: impl FnOnce(&Content) -> Primitives,
    ) -> (Result<(), EditRefusal>, HostOutput) {
        if self.user().is_some() && !self.may_type() {
            return (Err(EditRefusal::NotAllowed), HostOutput::default());
        }
        // As for an edit: a window let go may still send, and a document whose store failed takes nothing in (D3093).
        if !self.windows.contains(&window) || self.write_failed {
            return (Err(EditRefusal::DocumentClosing), HostOutput::default());
        }
        // As for typing: what the command sets is not for who is out (D3276).
        let (is_ready, mut output) = self.ready_to_write();
        if !is_ready {
            return (Err(EditRefusal::NoKeysYet), output);
        }
        output.extend(self.recover_if_it_waited(now));
        let Some((sessions, mut parts)) = self.parts() else {
            return (Err(EditRefusal::DocumentClosing), output);
        };
        output.extend(sessions.end_for(&mut parts, window, now));
        let done = if self.write_failed {
            Err(EditRefusal::DocumentClosing)
        } else {
            self.make(&mut output, now, lower)
        };
        let cause = Some((window, token));
        (done, self.finish(output, now, ShownTextChange::Any { cause }))
    }

    /// Makes the step of a command on main, as `lower` says.
    fn make(
        &mut self,
        output: &mut HostOutput,
        now: HostNow,
        lower: impl FnOnce(&Content) -> Primitives,
    ) -> Result<(), EditRefusal> {
        let user = self.user().ok_or(EditRefusal::DocumentClosing)?;
        let replica = self.replica_mut().ok_or(EditRefusal::DocumentClosing)?;
        let primitives = lower(replica.content());
        if !primitives.0.iter().all(sets_a_value_of_the_document) {
            return Err(EditRefusal::NotBuilt);
        }
        if primitives.0.is_empty() {
            return Ok(());
        }
        match replica.make(user, now.wall_seconds, primitives, &AllowAll) {
            Ok(step) => {
                HostParts::<S>::made_step(output, step.clone());
                Ok(())
            }
            Err(error) => {
                let why = refusal(&TypingFailure::Make(error));
                self.write_failed |= why == EditRefusal::DocumentClosing;
                Err(why)
            }
        }
    }

    /// Tells every window the page when it is another than they were told, whoever changed it and however that came here.
    pub(super) fn tell_page(&mut self, output: &mut HostOutput) {
        let page = self.page();
        if self.page_told.replace(page).is_some_and(|told| told != page) {
            self.tell_windows(output, &WindowEvent::Page(page));
        }
    }
}

/// Whether `primitive` only sets a value of the whole document that names no thing: such a value meets no lock, and nobody's
/// typing.
fn sets_a_value_of_the_document(primitive: &Primitive) -> bool {
    matches!(primitive, Primitive::Set { register, value, .. }
        if register.thing.is_none() && !matches!(value, Some(Value::Id(_))))
}

#[cfg(test)]
mod tests;
