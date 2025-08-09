# Rust Solana Vanity Address Generator

## 1. Install Rust

### Ubuntu/Debian

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
```

### MacOS

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
brew install sqlite3
```

## 2. Build and run

```bash
cargo build --release
cargo run --release
```

The program will create a vanity_keys.db SQLite database file in the current directory.

## Notes

Default threads: 8


