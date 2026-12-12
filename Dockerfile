# Imagem da API de exemplo em Rust: binário estático (musl) numa imagem Alpine mínima,
# executado por usuário sem privilégios. A porta vem da variável PORTA (padrão 8080).

# --- Estágio 1: compilação -------------------------------------------------------------------------
FROM rust:1-alpine AS compilacao
RUN apk add --no-cache musl-dev
WORKDIR /src

# Dependências primeiro, para aproveitar o cache de camadas quando só o código muda.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs \
 && cargo build --release --locked \
 && rm -rf src

COPY src src
RUN touch src/main.rs && cargo build --release --locked

# --- Estágio 2: execução ---------------------------------------------------------------------------
FROM alpine:3.21
RUN addgroup -S -g 10001 app && adduser -S -u 10001 -G app app
COPY --from=compilacao /src/target/release/api-rust-exemplo /usr/local/bin/api
USER app
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s CMD wget -qO- http://127.0.0.1:8080/health || exit 1
ENTRYPOINT ["/usr/local/bin/api"]
