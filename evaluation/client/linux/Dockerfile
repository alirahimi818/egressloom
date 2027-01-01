FROM rust:1-bookworm@sha256:2c873f08f668851095c2df73442a1a3097ba696d5a3ad46b05b52b69cf6b2e19 AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock LICENSE ./
COPY src src
COPY packs packs
COPY examples/client examples/client
COPY examples/offline examples/offline
COPY docs/offline.md docs/
RUN cargo build --locked --example client --bin egressloom-doctor && sh examples/offline/package.sh
RUN cargo build --locked --release --example client

FROM node:22-bookworm@sha256:9e8b1147e80ab337b0f2f41bfac690fea276ca07260da6131096cee403152d63 AS clients
WORKDIR /fixture
COPY evaluation/client/linux/package*.json ./
RUN npm ci --no-audit --no-fund && npm cache clean --force
ENV PATH="/fixture/node_modules/.bin:${PATH}" PYTHONDONTWRITEBYTECODE=1 HOME=/tmp/home
FROM clients AS package
COPY LICENSE ./
COPY evaluation/client/*.py evaluation/client/
COPY evaluation/client/bundle/*.py evaluation/client/bundle/
COPY --from=build /build/target/release/examples/client target/release/examples/client
RUN python3 -I -S evaluation/client/bundle/build.py target linux

FROM clients AS standalone
COPY --from=package /fixture/target/egressloom-check-linux.pyz check.pyz
COPY evaluation/client/bundle/check.sh ./
USER node
CMD ["sh", "check.sh", "check.pyz"]

FROM clients AS rehearsal
COPY --from=build /build/target/debug/examples/client target/debug/examples/client
COPY --from=build /build/target/egressloom-offline-*.tar.gz /fixture/preview.tar.gz
COPY --from=build /build/target/debug/egressloom-doctor /usr/local/bin/
COPY LICENSE ./
COPY src/adapters/chat/grep.json src/adapters/chat/
COPY docs/offline.md docs/
COPY examples/offline/install.sh examples/offline/*.json examples/offline/
COPY evaluation/deployment/probe.sh evaluation/deployment/check-archive.sh evaluation/deployment/transaction.sh evaluation/deployment/user-install.sh evaluation/deployment/
COPY evaluation/client/*.py evaluation/client/
COPY evaluation/client/linux/run.sh ./
USER node
CMD ["sh", "run.sh"]
