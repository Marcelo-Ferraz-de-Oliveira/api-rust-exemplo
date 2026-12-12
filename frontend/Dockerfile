# Imagem do frontend em Rust (Leptos): o cargo-leptos compila o servidor, o WebAssembly do
# navegador e o CSS (Tailwind + daisyUI). A imagem final é vazia (scratch): leva só o executável
# estático do servidor e os arquivos públicos, sem sistema operacional, shell ou ferramentas.

# --- Estágio 1: compilação -------------------------------------------------------------------------
# Debian, porque as ferramentas que o cargo-leptos baixa (wasm-bindgen, wasm-opt, Tailwind) são
# feitas para glibc.
FROM rust:1-bookworm AS compilacao
# Alvo WebAssembly do Rust e o cargo-leptos (ferramenta de compilação do Leptos).
RUN rustup target add wasm32-unknown-unknown && cargo install --locked cargo-leptos
# Alvo musl para o servidor (executável estático) e o compilador C da musl, caso alguma
# dependência precise compilar código C.
RUN apt-get update && apt-get install -y --no-install-recommends musl-tools \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-unknown-linux-musl
WORKDIR /app
COPY . .
# Plugin do daisyUI em versão fixa, usado pelo Tailwind (style/main.css).
ADD https://github.com/saadeghi/daisyui/releases/download/v5.8.3/daisyui.mjs style/daisyui.mjs
# Versão do Tailwind CSS baixada pelo cargo-leptos.
ENV LEPTOS_TAILWIND_VERSION=v4.3.5
RUN cargo leptos build --release

# --- Estágio 2: execução ---------------------------------------------------------------------------
FROM scratch
COPY --from=compilacao /app/target/x86_64-unknown-linux-musl/release/api-rust-frontend /api-rust-frontend
COPY --from=compilacao /app/target/site /site
# Configuração do Leptos em produção; API_URL é o endereço da API de tarefas.
ENV LEPTOS_OUTPUT_NAME=api-rust-frontend \
    LEPTOS_SITE_ROOT=/site \
    LEPTOS_SITE_PKG_DIR=pkg \
    LEPTOS_SITE_ADDR=0.0.0.0:8080 \
    API_URL=http://localhost:8080
# Usuário sem privilégios, informado pelo número (scratch não tem /etc/passwd).
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["/api-rust-frontend"]
