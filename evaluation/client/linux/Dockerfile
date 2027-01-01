FROM rust:1-bookworm@sha256:2c873f08f668851095c2df73442a1a3097ba696d5a3ad46b05b52b69cf6b2e19 AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock LICENSE ./
COPY src src
COPY packs packs
COPY examples/client examples/client
RUN cargo build --locked --release --features routes --example client --bin egressloom-doctor --bin egressloom
COPY examples/offline examples/offline
COPY docs/offline.md docs/
RUN sh examples/offline/package.sh

FROM node:22-bookworm@sha256:9e8b1147e80ab337b0f2f41bfac690fea276ca07260da6131096cee403152d63
WORKDIR /fixture
COPY evaluation/client/linux/package*.json ./
RUN npm ci --no-audit --no-fund && npm cache clean --force
ENV PATH="/fixture/node_modules/.bin:${PATH}" PYTHONDONTWRITEBYTECODE=1 HOME=/tmp/home
COPY --from=build /build/target/release/examples/client target/debug/examples/client
COPY --from=build /build/target/egressloom-offline-*.tar.gz /fixture/preview.tar.gz
COPY --from=build /build/target/release/egressloom /fixture/pilot/egressloom
COPY --from=build /build/target/release/egressloom-doctor /usr/local/bin/
COPY LICENSE ./
COPY src/adapters/chat/grep.json src/adapters/chat/
COPY docs/offline.md docs/
COPY examples/offline/install.sh examples/offline/*.json examples/offline/
COPY evaluation/deployment/probe.sh evaluation/deployment/check-archive.sh evaluation/deployment/transaction.sh evaluation/deployment/user-install.sh evaluation/deployment/
COPY evaluation/client/*.py evaluation/client/
COPY evaluation/client/linux/run.sh ./
RUN chmod -R a+rX evaluation examples docs src && chmod a+r LICENSE run.sh
USER node
CMD ["sh", "run.sh"]
