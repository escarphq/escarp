# syntax=docker/dockerfile:1

FROM rust:1.95-slim-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY rhemon_api rhemon_api
COPY rhemon_core rhemon_core
COPY migrations migrations
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked --package rhemon_api \
    && cp target/release/rhemon_api /usr/local/bin/rhemon_api

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --uid 10001 --user-group --no-create-home --shell /usr/sbin/nologin rhemon \
    && install --directory --owner=rhemon --group=rhemon /var/lib/rhemon/media
COPY --from=build /usr/local/bin/rhemon_api /usr/local/bin/rhemon_api
USER rhemon
ENV RHEMON_API_BIND_ADDRESS=0.0.0.0:8080 \
    RHEMON_LOG_FORMAT=json \
    RHEMON_MEDIA_LOCAL_DIRECTORY=/var/lib/rhemon/media
EXPOSE 8080
CMD ["rhemon_api"]
