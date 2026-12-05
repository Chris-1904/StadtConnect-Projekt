FROM rust:1.100.1-alpine3.23@sha256:b9b9d6f45c5f82e9e4fa064028381e9fda9092f38dd880f90d5471355b4711ee AS build
WORKDIR /workspace
COPY src/backend/ src/backend/
# Der PostgreSQL-Adapter bindet den Katalog zur Build-Zeit ein.
COPY StadtConnect/data/catalog.json StadtConnect/data/catalog.json
WORKDIR /workspace/src/backend
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    CARGO_PROFILE_RELEASE_STRIP=symbols cargo build --locked --release -p stadtconnect-server

FROM alpine:3.23.7@sha256:ff7f0c727dd796aa36787bfcd9a64bf35a6ce72a73451b3359fde849b6703d63
RUN apk upgrade --no-cache
COPY --from=build /workspace/src/backend/target/release/stadtconnect-server /usr/local/bin/stadtconnect-server
USER 65534:65534
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/stadtconnect-server"]
