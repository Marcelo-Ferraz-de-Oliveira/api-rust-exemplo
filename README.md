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

A imagem final tem só o binário estático sobre Alpine e roda com usuário sem privilégios.

## Licença

MIT. Veja [LICENSE](LICENSE).
