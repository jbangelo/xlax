//! Web page for next-letter hints in the four-letter word-ladder game.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic
    )
)]

mod dom;
mod state;

fn main() {
    #[cfg(debug_assertions)]
    console_error_panic_hook::set_once();
    if let Err(error) = dom::start() {
        web_sys::console::error_1(&error);
    }
}
