//! The browser layer: draws the [`State`] on the page and connects events.
//!
//! All page logic is in [`crate::state`]. This module only reads events,
//! calls `State` methods, saves to local storage, and draws the result.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{
    ClipboardEvent, Document, Element, Event, EventTarget, FocusEvent, HtmlElement,
    HtmlInputElement, InputEvent, KeyboardEvent, Storage,
};
use xlax::dictionary::Dictionary;

use crate::state::{HintView, MAX_LETTERS, State, clean_row, version_label};

/// The local storage key for the words.
const STORAGE_KEY: &str = "xlax.words";

/// What a handler changed: the page must be saved and drawn again, and
/// optionally a row must get the focus.
struct Update {
    focus: Option<usize>,
}

/// The state and the page elements that the handlers use.
struct Page {
    document: Document,
    ladder: Element,
    hint: HtmlElement,
    storage: Option<Storage>,
    state: State,
}

/// Starts the page: loads the saved words, draws them, and connects events.
///
/// # Errors
///
/// Returns an error if the page does not have the expected elements.
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    // Local storage can be missing or blocked (for example, in private mode).
    let storage = window.local_storage().ok().flatten();
    let saved = storage
        .as_ref()
        .and_then(|s| s.get_item(STORAGE_KEY).ok().flatten())
        .unwrap_or_default();

    let ladder = element(&document, "ladder")?;
    let hint = element(&document, "hint")?.dyn_into::<HtmlElement>()?;
    let hint_button = element(&document, "hint-button")?;
    let clear_button = element(&document, "clear-button")?;
    element(&document, "version")?.set_text_content(Some(&version_label()));

    let page = Rc::new(RefCell::new(Page {
        document,
        ladder: ladder.clone(),
        hint,
        storage,
        state: State::from_storage(&saved),
    }));
    page.borrow().render()?;

    listen(&ladder, "input", &page, on_input)?;
    listen(&ladder, "compositionend", &page, on_composition_end)?;
    listen(&ladder, "keydown", &page, on_keydown)?;
    listen(&ladder, "paste", &page, on_paste)?;
    listen(&ladder, "focusout", &page, on_focusout)?;
    listen(&ladder, "click", &page, on_remove_click)?;
    listen(&hint_button, "click", &page, on_hint_click)?;
    listen(&clear_button, "click", &page, on_clear_click)?;
    Ok(())
}

/// The element with this id.
fn element(document: &Document, id: &str) -> Result<Element, JsValue> {
    document
        .get_element_by_id(id)
        .ok_or_else(|| JsValue::from_str(&format!("no element #{id}")))
}

/// Connects `handler` to the event `name` on `target`.
///
/// The handler runs with the page borrowed. After it, the page is saved and
/// drawn, and only then is the focus moved, with no borrow held: moving the
/// focus sends a `focusout` event at once, and that handler must be able to
/// borrow the page. An event that comes while the page is borrowed (for
/// example, from an element that is removed during drawing) is ignored.
fn listen<E: JsCast + 'static>(
    target: &EventTarget,
    name: &str,
    page: &Rc<RefCell<Page>>,
    handler: fn(&mut Page, &E) -> Option<Update>,
) -> Result<(), JsValue> {
    let page = Rc::clone(page);
    let closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
        let Ok(event) = event.dyn_into::<E>() else {
            return;
        };
        let update = {
            let Ok(mut page) = page.try_borrow_mut() else {
                return;
            };
            handler(&mut page, &event)
        };
        let Some(update) = update else {
            return;
        };
        let focus_input = {
            let Ok(page) = page.try_borrow() else {
                return;
            };
            page.save();
            if let Err(error) = page.render() {
                web_sys::console::error_1(&error);
            }
            update.focus.and_then(|row| page.input(row))
        };
        if let Some(input) = focus_input {
            focus_at_end(&input);
        }
    });
    target.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref())?;
    // The handlers stay for the full life of the page.
    closure.forget();
    Ok(())
}

/// Focuses the input with the caret after the last letter.
fn focus_at_end(input: &HtmlInputElement) {
    let _ = input.focus();
    let end = u32::try_from(input.value().len()).unwrap_or(0);
    let _ = input.set_selection_range(end, end);
}

/// The row index (`data-row`) of the event target, or of its nearest parent
/// that has one.
fn target_row(target: Option<EventTarget>) -> Option<usize> {
    target?
        .dyn_ref::<Element>()?
        .closest("[data-row]")
        .ok()??
        .get_attribute("data-row")?
        .parse()
        .ok()
}

/// The input element that is the event target, and its row.
fn target_input(event: &Event) -> Option<(HtmlInputElement, usize)> {
    let input = event.target()?.dyn_into::<HtmlInputElement>().ok()?;
    let row = target_row(Some(input.clone().into()))?;
    Some((input, row))
}

fn on_input(page: &mut Page, event: &InputEvent) -> Option<Update> {
    let (input, row) = target_input(event)?;
    // While a phone keyboard composes a word, do not change the state or the
    // input (that breaks the composition); only show the letters in the
    // tiles. `compositionend` does the edit.
    if event.is_composing() {
        if let Some(row_element) = input.closest(".wrow").ok().flatten()
            && let Err(error) = update_tiles(&row_element, &clean_row(&input.value()))
        {
            web_sys::console::error_1(&error);
        }
        return None;
    }
    let focus = page.state.edit(row, &input.value());
    Some(Update { focus })
}

fn on_composition_end(page: &mut Page, event: &Event) -> Option<Update> {
    let (input, row) = target_input(event)?;
    let focus = page.state.edit(row, &input.value());
    Some(Update { focus })
}

fn on_keydown(page: &mut Page, event: &KeyboardEvent) -> Option<Update> {
    let (input, row) = target_input(event)?;
    match event.key().as_str() {
        "Enter" => {
            event.prevent_default();
            let focus = page.state.enter(row);
            focus.map(|_| Update { focus })
        }
        "Backspace" if input.value().is_empty() => {
            let focus = page.state.backspace_on_empty(row)?;
            event.prevent_default();
            Some(Update { focus: Some(focus) })
        }
        _ => None,
    }
}

fn on_paste(page: &mut Page, event: &ClipboardEvent) -> Option<Update> {
    let (_, row) = target_input(event)?;
    let text = event.clipboard_data()?.get_data("text").ok()?;
    let focus = page.state.paste(row, &text)?;
    event.prevent_default();
    Some(Update { focus: Some(focus) })
}

fn on_focusout(page: &mut Page, event: &FocusEvent) -> Option<Update> {
    let (_, row) = target_input(event)?;
    let before = page.state.rows().len();
    page.state.blur(row);
    if page.state.rows().len() == before {
        return None;
    }
    // A row was removed. If the focus is going to a row below it, that row
    // moved up by one.
    let focus = target_row(event.related_target()).map(|to| if to > row { to - 1 } else { to });
    Some(Update { focus })
}

fn on_remove_click(page: &mut Page, event: &Event) -> Option<Update> {
    let button = event
        .target()?
        .dyn_into::<Element>()
        .ok()?
        .closest("button.x")
        .ok()??;
    let row = target_row(Some(button.into()))?;
    page.state.remove(row);
    Some(Update { focus: None })
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "all handlers have the signature that `listen` takes"
)]
fn on_hint_click(page: &mut Page, _event: &Event) -> Option<Update> {
    page.state.ask(Dictionary::embedded());
    Some(Update { focus: None })
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "all handlers have the signature that `listen` takes"
)]
fn on_clear_click(page: &mut Page, _event: &Event) -> Option<Update> {
    page.state.clear();
    Some(Update { focus: Some(0) })
}

impl Page {
    /// Writes the words to local storage. Errors are ignored: the page works
    /// without saving.
    fn save(&self) {
        if let Some(storage) = &self.storage {
            let _ = storage.set_item(STORAGE_KEY, &self.state.to_storage());
        }
    }

    /// The input element of a row.
    fn input(&self, row: usize) -> Option<HtmlInputElement> {
        let row = self.ladder.children().item(u32::try_from(row).ok()?)?;
        row.query_selector("input").ok()??.dyn_into().ok()
    }

    /// Draws the rows and the hint area.
    ///
    /// Row elements are only added or removed at the end, and all rows are
    /// updated in place. So the input that the player types in is never
    /// replaced, and the phone keyboard and the caret stay where they are.
    fn render(&self) -> Result<(), JsValue> {
        let rows = self.state.rows();
        let children = self.ladder.children();
        while (children.length() as usize) < rows.len() {
            let new_row = self.make_row()?;
            self.ladder.append_child(&new_row)?;
        }
        while (children.length() as usize) > rows.len() {
            if let Some(extra) = self.ladder.last_element_child() {
                extra.remove();
            }
        }
        let bad_row = match self.state.hint() {
            Some(HintView::Error { bad_row, .. }) => *bad_row,
            _ => None,
        };
        let last = rows.len().saturating_sub(1);
        for (index, text) in rows.iter().enumerate() {
            let Some(row) = children.item(u32::try_from(index).map_err(|_| "too many rows")?)
            else {
                continue;
            };
            update_row(&row, index, text, index == last, bad_row == Some(index))?;
        }
        self.render_hint()
    }

    /// A new, empty row element.
    fn make_row(&self) -> Result<Element, JsValue> {
        let row = self.document.create_element("div")?;
        row.set_class_name("wrow");

        let number = self.document.create_element("span")?;
        number.set_class_name("n");
        row.append_child(&number)?;

        let tiles = self.document.create_element("div")?;
        tiles.set_class_name("tiles");
        let input = self.document.create_element("input")?;
        input.set_class_name("word");
        for (name, value) in [
            ("maxlength", "4"),
            ("autocomplete", "off"),
            ("autocorrect", "off"),
            ("autocapitalize", "characters"),
            ("spellcheck", "false"),
            ("enterkeyhint", "next"),
        ] {
            input.set_attribute(name, value)?;
        }
        tiles.append_child(&input)?;
        for _ in 0..MAX_LETTERS {
            let tile = self.document.create_element("span")?;
            tile.set_class_name("tile");
            tiles.append_child(&tile)?;
        }
        row.append_child(&tiles)?;

        let remove = self.document.create_element("button")?;
        remove.set_class_name("x");
        remove.set_attribute("type", "button")?;
        remove.set_text_content(Some("×"));
        row.append_child(&remove)?;
        Ok(row)
    }

    /// Draws the hint area from the state.
    fn render_hint(&self) -> Result<(), JsValue> {
        let Some(view) = self.state.hint() else {
            self.hint.set_hidden(true);
            self.hint.set_text_content(None);
            return Ok(());
        };
        self.hint.set_text_content(None);
        let (class, message) = match view {
            HintView::Hint {
                word,
                marked,
                message,
            } => {
                let tiles = self.document.create_element("div")?;
                tiles.set_class_name("tiles");
                for (index, letter) in word.chars().enumerate() {
                    let tile = self.document.create_element("span")?;
                    tile.set_class_name(if index == *marked { "tile hl" } else { "tile" });
                    tile.set_text_content(Some(&letter.to_string()));
                    tiles.append_child(&tile)?;
                }
                self.hint.append_child(&tiles)?;
                ("hint ok", message)
            }
            HintView::Done { message } => ("hint done", message),
            HintView::Error { message, .. } => ("hint err", message),
        };
        let text = self.document.create_element("p")?;
        text.set_text_content(Some(message));
        self.hint.append_child(&text)?;
        self.hint.set_class_name(class);
        self.hint.set_hidden(false);
        Ok(())
    }
}

/// Updates one row element to show `text` at `index`.
fn update_row(
    row: &Element,
    index: usize,
    text: &str,
    is_last: bool,
    is_bad: bool,
) -> Result<(), JsValue> {
    let number = (index + 1).to_string();
    let data_row = index.to_string();
    row.set_attribute("data-row", &data_row)?;
    row.class_list().toggle_with_force("bad", is_bad)?;

    if let Some(n) = row.query_selector(".n")? {
        n.set_text_content(Some(&number));
    }
    if let Some(input) = row.query_selector("input")? {
        let input: HtmlInputElement = input.dyn_into()?;
        input.set_attribute("data-row", &data_row)?;
        input.set_attribute("aria-label", &format!("Word {number}"))?;
        // Set the value only if it is different, so that the caret and an
        // active composition are not reset.
        if input.value() != text {
            input.set_value(text);
        }
    }
    update_tiles(row, text)?;
    if let Some(remove) = row.query_selector("button.x")? {
        let remove: HtmlElement = remove.dyn_into()?;
        remove.set_attribute("data-row", &data_row)?;
        remove.set_attribute("aria-label", &format!("Remove word {number}"))?;
        remove.set_hidden(is_last);
    }
    Ok(())
}

/// Shows `text` in the tiles of a row, and marks the tile for the next letter.
fn update_tiles(row: &Element, text: &str) -> Result<(), JsValue> {
    let tiles = row.query_selector_all(".tile")?;
    let mut letters = text.chars();
    for position in 0..tiles.length() {
        let Some(tile) = tiles
            .item(position)
            .and_then(|t| t.dyn_into::<Element>().ok())
        else {
            continue;
        };
        let letter = letters.next().map(String::from);
        tile.set_text_content(letter.as_deref());
        tile.class_list()
            .toggle_with_force("next", position as usize == text.len())?;
    }
    Ok(())
}
