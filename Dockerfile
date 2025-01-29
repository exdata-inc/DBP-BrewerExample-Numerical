FROM rust:1.83

WORKDIR /app

COPY Cargo.toml Cargo.lock ./

CMD ["tail", "-f", "/dev/null"]