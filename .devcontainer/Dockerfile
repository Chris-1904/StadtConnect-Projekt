FROM node:24.22.2-trixie-slim@sha256:0820eaa85e07d0490446dd01d14707e17e6108a36988cf374899cd057eb3812d AS node
FROM docker:28.5.2-cli@sha256:625d9431a9f54c5a2bc90f24f0e1c3d55b1349fd857dd85035f98c2c9acbdd4d AS docker-cli
FROM rust:1.100.1-trixie@sha256:81a87d0b3d296888fc77f27fa8cd09a17b211a77f029254cbd6e67d148ec4539

COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules/npm /usr/local/lib/node_modules/npm
COPY --from=docker-cli /usr/local/bin/docker /usr/local/bin/docker
COPY --from=docker-cli /usr/local/libexec/docker/cli-plugins/ /usr/local/libexec/docker/cli-plugins/

# Das Binary bleibt auch mit dem benutzerspezifischen CARGO_HOME im PATH.
RUN rustup component add llvm-tools-preview \
    && cargo install --locked --root /usr/local cargo-llvm-cov --version 0.9.3

ENV PLAYWRIGHT_BROWSERS_PATH=/opt/playwright
COPY StadtConnect/package.json StadtConnect/package-lock.json /tmp/stadtconnect-browser/

# Versionsstand für Debian-Pakete und Browserbibliotheken auf beiden Architekturen.
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
    && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx \
    && sed -i \
        -e 's|http://deb.debian.org/debian-security|https://snapshot.debian.org/archive/debian-security/20261205T000000Z|' \
        -e 's|http://deb.debian.org/debian|https://snapshot.debian.org/archive/debian/20261205T000000Z|' \
        -e '/^URIs:/a Check-Valid-Until: no' /etc/apt/sources.list.d/debian.sources \
    && apt-get update \
    && apt-get install -y --no-install-recommends git make openssl python3 \
    && rustup component add rustfmt clippy \
    && npm --prefix /tmp/stadtconnect-browser ci \
    && /tmp/stadtconnect-browser/node_modules/.bin/playwright install --with-deps chromium \
    && rm -rf /var/lib/apt/lists/* /tmp/stadtconnect-browser /root/.npm \
    && groupadd --gid 29999 docker-access \
    && useradd --create-home --shell /bin/bash --groups docker-access vscode

ENV CARGO_HOME=/home/vscode/.cargo \
    CARGO_TARGET_DIR=/home/vscode/.cache/stadtconnect-target
USER vscode
WORKDIR /workspaces/StadtConnect
