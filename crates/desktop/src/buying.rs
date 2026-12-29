//! What the user decides after the shelf changed, and the shopping list.

use gpui_kit::{ClipboardItem, Context, Window};

use crate::{
    Desk, look,
    state::{Place, list_as_text, offer_change},
    work::{Ask, ListFor},
};

pub(crate) const TAKE: &str = "take-offers";
pub(crate) const KEEP: &str = "keep-offers";

impl Desk {
    /// Updates the steps that today's shelf would change, or keeps them as they are.
    pub fn answer_offers(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(open) = self.state.open.as_ref().filter(|o| o.is_compared()) else {
            return;
        };
        let (Some(loaded), offers) = (&open.loaded, open.offers()) else {
            return;
        };
        if !offers.is_empty() {
            let change = offer_change(&loaded.stored, &offers, keep);
            self.change_project(change, cx);
        }
    }

    /// The buttons of the offers are gone after an answer, so the focus goes to what takes it back.
    pub(crate) fn offers_answered(&self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.state.open.as_ref();
        let is_left = open.is_some_and(|o| !o.offers().is_empty());
        let had_focus = [TAKE, KEEP].map(|id| look::focus_of(&id.into(), cx).is_focused(window));
        if !is_left && had_focus.contains(&true) {
            look::focus_of(&"undo".into(), cx).focus(window, cx);
        }
    }

    pub fn open_shopping(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.open_shopping();
        self.shopping_list.set_offset(Default::default());
        self.ask_list();
        self.shown_changed(window, cx);
    }

    /// Escape: back to where the list was opened.
    pub(crate) fn leave_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.state.back() {
            self.go(place, window, cx);
        }
    }

    pub fn list_for(&mut self, of: ListFor, cx: &mut Context<Self>) {
        self.state.list_for(of);
        self.ask_list();
        cx.notify();
    }

    /// Asks for the list that is shown, or for none if it is not.
    pub(crate) fn ask_list(&self) {
        let of = self.state.shopping.as_ref().map(|s| s.of.clone());
        self.work.ask(Ask::Shopping(of));
    }

    pub fn copy_list(&mut self, cx: &mut Context<Self>) {
        let heading = self.words.get("optional-to-buy");
        let shopping = self.state.shopping.as_mut();
        let Some(shopping) = shopping.filter(|_| self.state.place == Place::Shopping) else {
            return;
        };
        if let Some(Ok(list)) = &shopping.list {
            let text = list_as_text(list, &heading);
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            shopping.is_copied = true;
            cx.notify();
        }
    }
}
