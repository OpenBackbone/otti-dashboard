# syntax=docker/dockerfile:1

FROM rust:bookworm AS build
WORKDIR /src

# Optional crate registry mirror; empty uses crates.io.
ARG CARGO_REGISTRY_MIRROR=""
RUN if [ -n "$CARGO_REGISTRY_MIRROR" ]; then \
        printf '[source.crates-io]\nreplace-with = "mirror"\n\n[source.mirror]\nregistry = "%s"\n' \
            "$CARGO_REGISTRY_MIRROR" > "$CARGO_HOME/config.toml"; \
    fi

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY assets ./assets
# Cache mounts keep downloaded crates and compiled dependencies between builds
# so source-only edits recompile just this crate.
RUN --mount=type=cache,id=otti-dashboard-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=otti-dashboard-target,target=/src/target \
    cargo build --release --locked \
    && install -m 0755 target/release/otti-dashboard /usr/local/bin/otti-dashboard

FROM debian:bookworm-slim

# Optional Debian package mirror; empty uses deb.debian.org.
ARG APT_MIRROR=""
RUN if [ -n "$APT_MIRROR" ]; then \
        sed -i "s|http://deb.debian.org|${APT_MIRROR}|g" /etc/apt/sources.list.d/debian.sources; \
    fi \
    && apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=build /usr/local/bin/otti-dashboard /usr/local/bin/otti-dashboard
RUN useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin dashboard

USER dashboard
EXPOSE 8099
ENTRYPOINT ["/usr/local/bin/otti-dashboard"]
CMD ["serve"]
