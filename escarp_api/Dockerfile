# syntax=docker/dockerfile:1

FROM rust:1.95-slim-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY escarp_api escarp_api
COPY escarp_core escarp_core
COPY migrations migrations
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked --package escarp_api \
    && cp target/release/escarp_api /usr/local/bin/escarp_api

FROM debian:trixie-slim
RUN useradd --uid 10001 --user-group --no-create-home --shell /usr/sbin/nologin escarp
COPY --from=build /usr/local/bin/escarp_api /usr/local/bin/escarp_api
USER escarp
ENV ESCARP_API_BIND_ADDRESS=0.0.0.0:8080 \
    ESCARP_LOG_FORMAT=json
EXPOSE 8080
CMD ["escarp_api"]
