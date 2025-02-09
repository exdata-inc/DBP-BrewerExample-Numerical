FROM rust:1.83

WORKDIR /app

COPY Cargo.toml Cargo.lock ./

RUN apt-get update && apt-get install -y protobuf-compiler build-essential

CMD ["tail", "-f", "/dev/null"]