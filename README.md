# API de exemplo em Rust

API REST de exemplo feita em Rust com [axum](https://github.com/tokio-rs/axum), com a especificação OpenAPI gerada a partir do código pelo [utoipa](https://github.com/juhaku/utoipa) e o Swagger UI incluído no binário.

O recurso de exemplo é um cadastro de **tarefas** guardado em memória (os dados somem quando a aplicação reinicia), limitado a 1.000 tarefas.

## Rotas

| Método | Caminho | Descrição |
| --- | --- | --- |
| `GET` | `/api/v1/tarefas` | Lista as tarefas |
| `POST` | `/api/v1/tarefas` | Cria uma tarefa (`{"titulo": "..."}`) |
| `GET` | `/api/v1/tarefas/{id}` | Busca uma tarefa |
| `PATCH` | `/api/v1/tarefas/{id}` | Altera título e/ou `concluida` |
| `DELETE` | `/api/v1/tarefas/{id}` | Remove uma tarefa |
| `GET` | `/health` | Saúde da aplicação |
| `GET` | `/swagger-ui/` | Swagger UI |
| `GET` | `/api-docs/openapi.json` | Especificação OpenAPI |

Erros de regra de negócio usam o formato `{"mensagem": "..."}`.

## Executar

Com Rust instalado:

```sh
cargo test
cargo run          # porta 8080; mude com PORTA=9000 cargo run
```

Abra `http://localhost:8080/swagger-ui/`.

Com Docker:

```sh
docker build -t api-rust-exemplo .
docker run --rm -p 8080:8080 api-rust-exemplo
```

A imagem final é vazia (`scratch`): tem só o binário estático (compilado para musl) e roda com usuário sem privilégios. Como não há `wget` nem `curl` na imagem, a verificação de saúde do Docker é feita pelo próprio executável (`/api saude`).

## Frontend (Leptos)

A pasta [`frontend/`](frontend) tem uma interface web para a API, escrita só em Rust com o [Leptos](https://leptos.dev), sem arquivos HTML, CSS ou JavaScript escritos à mão:

- A página é montada com a sintaxe de funções do Leptos (`html::div().child(...)`), inclusive o documento HTML (`shell`).
- O servidor gera o HTML e o navegador o torna interativo com WebAssembly (hidratação).
- A aparência vem do [Tailwind CSS](https://tailwindcss.com) e do [daisyUI](https://daisyui.com): as classes ficam no código Rust, e `style/main.css` só configura o Tailwind (importa, indica os arquivos `.rs` e carrega o plugin daisyUI, baixado na compilação).
- O navegador não fala com a API: ele chama funções de servidor do Leptos, e o servidor do frontend chama a API pelo endereço em `API_URL`.

Com Docker:

```sh
cd frontend
docker build -t api-rust-frontend .
docker run --rm -p 3000:8080 -e API_URL=http://endereco-da-api:8080 api-rust-frontend
```

A imagem final também é vazia (`scratch`): o servidor é compilado para musl (executável estático), e a imagem leva só ele e os arquivos públicos (`/site`).

Sem Docker, com `rustup target add wasm32-unknown-unknown`, `cargo install cargo-leptos` e o [`daisyui.mjs`](https://github.com/saadeghi/daisyui/releases) salvo em `frontend/style/`: `cargo leptos watch` dentro de `frontend/`.

## Licença

MIT. Veja [LICENSE](LICENSE).
