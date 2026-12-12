# Imagem da API de exemplo em Rust: binário estático (musl) numa imagem vazia (scratch), sem
# sistema operacional, shell ou ferramentas; só o executável. A porta vem da variável PORTA
# (padrão 8080).

# --- Estágio 1: compilação -------------------------------------------------------------------------
# No Alpine o Rust compila para musl e gera, por padrão, um executável estático, que não depende
# de nenhuma biblioteca do sistema e por isso roda numa imagem vazia.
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
FROM scratch
COPY --from=compilacao /src/target/release/api-rust-exemplo /api
# Usuário sem privilégios, informado pelo número (scratch não tem /etc/passwd).
USER 10001:10001
EXPOSE 8080
# Sem wget ou curl na imagem: o próprio executável faz a verificação de saúde. Durante os
# primeiros 10 s, verifica a cada segundo, para o contêiner ficar "healthy" logo (o Traefik só
# encaminha tráfego para contêineres saudáveis).
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --start-interval=1s CMD ["/api", "saude"]
ENTRYPOINT ["/api"]
