# xlaxle

A small hint helper for [Poople](https://poople.io), the daily word-ladder
game. You change one letter at a time to get from a four-letter start word to
POOP.

When you are stuck, open the "💩 Hint" page, type the words you have played in
the tile rows, and press **Hint, please**. It tells you one letter to change,
for example "Change letter 1 to E." It does not show the full next word or the
route.

Your words stay after a reload until you press **Clear all**. The page follows
your system's light or dark setting.

## Web page

The page is Rust compiled to WebAssembly, with no hand-written JavaScript. You
need [Trunk](https://trunkrs.dev) and the `wasm32-unknown-unknown` target:

```sh
rustup target add wasm32-unknown-unknown
cd web
trunk serve            # try it at http://127.0.0.1:8080
trunk build --release  # static files in web/dist/
```

## Development

```sh
cargo test                                                   # all crates
cargo clippy --all-targets -- -D warnings                    # clippy::pedantic is denied
cargo clippy -p web --target wasm32-unknown-unknown -- -D warnings
```

- `src/`: the `xlaxle` library (word list and hint logic).
- `web/src/state.rs`: the page logic, in pure Rust, tested with `cargo test`.
- `web/src/dom.rs`: the browser layer (`web-sys`).

## License

MIT. See [LICENSE](LICENSE).
