set shell := ["bash", "-euo", "pipefail", "-c"]
# Settings of `.env`, if there is one, replace the defaults below
set dotenv-load

export PHOTODYSSEY_DATA_DIRECTORY := env("PHOTODYSSEY_DATA_DIRECTORY", justfile_directory() / ".development-data")

# List the recipes
default:
    @just --list

# Install the frontend dependencies
install:
    cd frontend && npm ci

# Run the backend for development, configured by `.env`. Photos can be indexed anywhere under `photos`
backend photos=env("PHOTODYSSEY_SOURCE_ROOTS", home_directory()): (serve photos)

# The same, optimised: slower to build, much faster to index and browse a large library
backend-release photos=env("PHOTODYSSEY_SOURCE_ROOTS", home_directory()): (serve photos "--release")

[private]
serve photos *options:
    cd backend && PHOTODYSSEY_SOURCE_ROOTS={{ quote(photos) }} PHOTODYSSEY_ADMIN_BASE_URL={{ quote(env("PHOTODYSSEY_ADMIN_BASE_URL", "http://localhost:5173")) }} PHOTODYSSEY_INSECURE_COOKIES={{ quote(env("PHOTODYSSEY_INSECURE_COOKIES", "true")) }} cargo run {{ options }} -- serve

# Run the frontend for development, on http://localhost:5173
frontend:
    cd frontend && npm run dev

# Serve the built application to the local network over plain HTTP, to try it on a phone
phone photos=env("PHOTODYSSEY_SOURCE_ROOTS", home_directory()):
    #!/usr/bin/env bash
    set -euo pipefail
    address=$(ipconfig getifaddr en0 || ipconfig getifaddr en1)
    (cd frontend && npm run build)
    cd backend
    cargo build --release
    echo "Open http://$address:8090 on the phone, on the same network. Control + C to stop."
    PHOTODYSSEY_LISTEN_ADDRESS="$address:8090" \
    PHOTODYSSEY_ADMIN_BASE_URL="http://$address:8090" \
    PHOTODYSSEY_INSECURE_COOKIES=true \
    PHOTODYSSEY_FRONTEND_DIRECTORY=../frontend/dist \
    PHOTODYSSEY_SOURCE_ROOTS={{ quote(photos) }} \
        target/release/photodyssey serve

# Create an admin account in the development data
create-account username display_name:
    cd backend && cargo run -- account create --username {{ quote(username) }} --display-name {{ quote(display_name) }}

# Regenerate the OpenAPI document and the TypeScript client, after an API change
generate-client:
    cd backend && cargo run -- openapi --output ../frontend/openapi.json
    cd frontend && npm run generate:client

# Refresh the checked SQL metadata, after a change to a query or a migration
prepare-queries:
    #!/usr/bin/env bash
    set -euo pipefail
    cd backend
    if [ ! -x .tools/bin/sqlx ]; then
        cargo install sqlx-cli --version 0.9.1 --locked --no-default-features -F sqlite --root "$PWD/.tools"
    fi
    mkdir -p target
    rm -f target/prepare.db*
    export DATABASE_URL="sqlite://$PWD/target/prepare.db" PATH="$PWD/.tools/bin:$PATH"
    sqlx database create
    sqlx migrate run
    cargo sqlx prepare -- --all-targets

# Format everything
format:
    cd backend && cargo fmt
    cd frontend && npm run format

# Everything continuous integration checks, except the end-to-end tests
check: check-backend check-frontend

check-backend:
    cd backend && cargo fmt --check
    cd backend && SQLX_OFFLINE=true cargo clippy --all-targets
    cd backend && SQLX_OFFLINE=true cargo test

check-frontend:
    cd frontend && npm run format:check
    cd frontend && npm run typecheck
    cd frontend && npm run lint
    cd frontend && npm run check:messages
    cd frontend && npm run test
    cd frontend && npm run build

# Browser tests against the real backend, which they build and start
end-to-end:
    cd frontend && npm run test:end-to-end
