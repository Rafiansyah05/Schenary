FROM rust:1.100-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates ffmpeg \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --no-create-home schenary
COPY --from=build /src/target/release/schenary-api /usr/local/bin/schenary-api
USER schenary
ENV BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
CMD ["schenary-api"]
