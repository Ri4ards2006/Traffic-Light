# CLAIMS — Traffic-Light (`feat/rust-port`)

| Claim | Beleg-Pfad | Status |
| :--- | :--- | :--- |
| Invalid FSM transitions rejected at compile time (Typestate) | `rust-typestate/src/lib.rs` (`cargo test --doc`: 2/2 `compile_fail`) | OK |
| 1,000,000-tick parity matches Goose & Rust baseline | `tests/golden/traffic_light_parity.txt` (`trace_crc32=0x61bb7267`) | OK |
| `ratatui` TUI compiles on host | `rust-typestate/src/main.rs` (`cargo build --release`) | OK |
| `avr-hal` AVR binary size / hardware build | — | ABGESCHWÄCHT *(blockiert: `avr-gcc` fehlt auf Host; in WP4 übersprungen)* |
