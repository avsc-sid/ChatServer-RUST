cp .env.example .env
rustup update
cargo clean
cargo install sqlx-cli
sqlx database create
sqlx migrate run
