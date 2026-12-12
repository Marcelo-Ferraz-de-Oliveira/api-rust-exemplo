# Imagem do frontend em Rust (Leptos): o cargo-leptos compila o servidor, o WebAssembly do
# navegador e o CSS (Tailwind + daisyUI); a imagem final leva só o executável e os arquivos públicos.

# --- Estágio 1: compilação -------------------------------------------------------------------------
FROM rust:1-bookworm AS compilacao
# Alvo WebAssembly do Rust e o cargo-leptos (ferramenta de compilação do Leptos).
RUN rustup target add wasm32-unknown-unknown && cargo install --locked cargo-leptos
WORKDIR /app
COPY . .
# Plugin do daisyUI em versão fixa, usado pelo Tailwind (style/main.css).
ADD https://github.com/saadeghi/daisyui/releases/download/v5.8.3/daisyui.mjs style/daisyui.mjs
# Versão do Tailwind CSS baixada pelo cargo-leptos.
ENV LEPTOS_TAILWIND_VERSION=v4.3.5
RUN cargo leptos build --release

# --- Estágio 2: execução ---------------------------------------------------------------------------
FROM debian:bookworm-slim
RUN useradd --system --uid 10001 app
WORKDIR /app
COPY --from=compilacao /app/target/release/api-rust-frontend /app/api-rust-frontend
COPY --from=compilacao /app/target/site /app/site
# Configuração do Leptos em produção; API_URL é o endereço da API de tarefas.
ENV LEPTOS_OUTPUT_NAME=api-rust-frontend \
    LEPTOS_SITE_ROOT=/app/site \
    LEPTOS_SITE_PKG_DIR=pkg \
    LEPTOS_SITE_ADDR=0.0.0.0:8080 \
    API_URL=http://localhost:8080
USER app
EXPOSE 8080
ENTRYPOINT ["/app/api-rust-frontend"]
