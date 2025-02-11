FROM rust:latest AS builder

WORKDIR /usr/src/app

COPY . .

RUN apt-get update && apt-get install -y protobuf-compiler build-essential

RUN cargo build --release

FROM rust:latest

WORKDIR /app

COPY --from=builder /usr/src/app/target/release/dbp-brewer-example-numerical /usr/local/bin/dbp-brewer-example-numerical

ENTRYPOINT ["dbp-brewer-example-numerical"]
CMD []