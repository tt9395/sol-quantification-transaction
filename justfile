set dotenv-load := true

release:
    cargo build --release

build:
    cargo build

build-exec-agent:
    cargo build -p sniper

build-exec-core:
    cargo build -p trade_server

build-api-server-docker:
    docker build -f crates/api-server/Dockerfile -t api-server .

fmt:
    cargo fmt \
    -p trade_server \
    -p trading_types \
    -p tx_sub \
    -p ingester \
    -p sniper \
    -p leader_monitor \
    -p api-server \
    -- --config imports_granularity=Crate,group_imports=StdExternalCrate

fix:
    cargo fix --lib --allow-dirty -p tx_sub
    cargo fix --lib --allow-dirty -p trade_server
    cargo fix --lib --allow-dirty -p leader_monitor

lint:
    cargo clippy

doc:
    cargo doc --open

udeps:
    cargo udeps -p api-server

port-forward:
    ssh -L 3000:localhost:3000 edge-a
