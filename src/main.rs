//! API REST de exemplo em Rust: cadastro de tarefas em memória, com documentação OpenAPI
//! gerada a partir do código (utoipa) e Swagger UI em `/swagger-ui/`.

use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Redirect,
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use utoipa::{OpenApi, ToSchema};
use utoipa_swagger_ui::SwaggerUi;

/// Limite de tarefas guardadas em memória, para a API pública não crescer sem controle.
const MAXIMO_TAREFAS: usize = 1000;
/// Tamanho máximo do título, em caracteres.
const MAXIMO_TITULO: usize = 200;

/// Uma tarefa cadastrada.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Tarefa {
    /// Identificador gerado pela API.
    #[schema(example = 1)]
    pub id: u64,
    /// Descrição curta da tarefa.
    #[schema(example = "Estudar Rust")]
    pub titulo: String,
    /// Indica se a tarefa foi concluída.
    #[schema(example = false)]
    pub concluida: bool,
}

/// Dados para criar uma tarefa.
#[derive(Debug, Deserialize, ToSchema)]
pub struct NovaTarefa {
    /// Descrição curta, de 1 a 200 caracteres.
    #[schema(example = "Estudar Rust")]
    pub titulo: String,
}

/// Campos que podem ser alterados; os ausentes ficam como estão.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AlteracaoTarefa {
    #[schema(example = "Estudar Rust e axum")]
    pub titulo: Option<String>,
    #[schema(example = true)]
    pub concluida: Option<bool>,
}

/// Formato único de erro.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Erro {
    #[schema(example = "Tarefa 42 não encontrada")]
    pub mensagem: String,
}

/// Estado de saúde da aplicação.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Saude {
    #[schema(example = "UP")]
    pub status: String,
}

#[derive(Default)]
struct Estado {
    tarefas: RwLock<HashMap<u64, Tarefa>>,
    ultimo_id: AtomicU64,
}

type EstadoCompartilhado = Arc<Estado>;
type RespostaErro = (StatusCode, Json<Erro>);

fn erro(status: StatusCode, mensagem: impl Into<String>) -> RespostaErro {
    (status, Json(Erro { mensagem: mensagem.into() }))
}

fn validar_titulo(titulo: &str) -> Result<String, RespostaErro> {
    let titulo = titulo.trim();
    let tamanho = titulo.chars().count();
    if tamanho == 0 || tamanho > MAXIMO_TITULO {
        return Err(erro(
            StatusCode::BAD_REQUEST,
            format!("O título deve ter de 1 a {MAXIMO_TITULO} caracteres"),
        ));
    }
    Ok(titulo.to_string())
}

/// Verificação de saúde, para o orquestrador e o proxy.
#[utoipa::path(get, path = "/health", tag = "Saúde",
    responses((status = 200, description = "Aplicação no ar", body = Saude)))]
async fn saude() -> Json<Saude> {
    Json(Saude { status: "UP".into() })
}

/// Lista todas as tarefas, em ordem de criação.
#[utoipa::path(get, path = "/api/v1/tarefas", tag = "Tarefas",
    responses((status = 200, description = "Lista de tarefas", body = [Tarefa])))]
async fn listar(State(estado): State<EstadoCompartilhado>) -> Json<Vec<Tarefa>> {
    let mut tarefas: Vec<Tarefa> = estado.tarefas.read().await.values().cloned().collect();
    tarefas.sort_by_key(|t| t.id);
    Json(tarefas)
}

/// Cria uma tarefa.
#[utoipa::path(post, path = "/api/v1/tarefas", tag = "Tarefas", request_body = NovaTarefa,
    responses(
        (status = 201, description = "Tarefa criada", body = Tarefa),
        (status = 400, description = "Título inválido", body = Erro),
        (status = 409, description = "Limite de tarefas atingido", body = Erro)))]
async fn criar(
    State(estado): State<EstadoCompartilhado>,
    Json(nova): Json<NovaTarefa>,
) -> Result<(StatusCode, Json<Tarefa>), RespostaErro> {
    let titulo = validar_titulo(&nova.titulo)?;
    let mut tarefas = estado.tarefas.write().await;
    if tarefas.len() >= MAXIMO_TAREFAS {
        return Err(erro(
            StatusCode::CONFLICT,
            format!("Limite de {MAXIMO_TAREFAS} tarefas atingido; remova alguma antes de criar outra"),
        ));
    }
    let id = estado.ultimo_id.fetch_add(1, Ordering::SeqCst) + 1;
    let tarefa = Tarefa { id, titulo, concluida: false };
    tarefas.insert(id, tarefa.clone());
    Ok((StatusCode::CREATED, Json(tarefa)))
}

/// Busca uma tarefa pelo identificador.
#[utoipa::path(get, path = "/api/v1/tarefas/{id}", tag = "Tarefas",
    params(("id" = u64, Path, description = "Identificador da tarefa")),
    responses(
        (status = 200, description = "Tarefa encontrada", body = Tarefa),
        (status = 404, description = "Tarefa não encontrada", body = Erro)))]
async fn obter(
    State(estado): State<EstadoCompartilhado>,
    Path(id): Path<u64>,
) -> Result<Json<Tarefa>, RespostaErro> {
    estado
        .tarefas
        .read()
        .await
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or_else(|| erro(StatusCode::NOT_FOUND, format!("Tarefa {id} não encontrada")))
}

/// Altera o título ou a situação de uma tarefa.
#[utoipa::path(patch, path = "/api/v1/tarefas/{id}", tag = "Tarefas", request_body = AlteracaoTarefa,
    params(("id" = u64, Path, description = "Identificador da tarefa")),
    responses(
        (status = 200, description = "Tarefa alterada", body = Tarefa),
        (status = 400, description = "Título inválido", body = Erro),
        (status = 404, description = "Tarefa não encontrada", body = Erro)))]
async fn alterar(
    State(estado): State<EstadoCompartilhado>,
    Path(id): Path<u64>,
    Json(alteracao): Json<AlteracaoTarefa>,
) -> Result<Json<Tarefa>, RespostaErro> {
    let titulo = alteracao.titulo.as_deref().map(validar_titulo).transpose()?;
    let mut tarefas = estado.tarefas.write().await;
    let tarefa = tarefas
        .get_mut(&id)
        .ok_or_else(|| erro(StatusCode::NOT_FOUND, format!("Tarefa {id} não encontrada")))?;
    if let Some(titulo) = titulo {
        tarefa.titulo = titulo;
    }
    if let Some(concluida) = alteracao.concluida {
        tarefa.concluida = concluida;
    }
    Ok(Json(tarefa.clone()))
}

/// Remove uma tarefa.
#[utoipa::path(delete, path = "/api/v1/tarefas/{id}", tag = "Tarefas",
    params(("id" = u64, Path, description = "Identificador da tarefa")),
    responses(
        (status = 204, description = "Tarefa removida"),
        (status = 404, description = "Tarefa não encontrada", body = Erro)))]
async fn remover(
    State(estado): State<EstadoCompartilhado>,
    Path(id): Path<u64>,
) -> Result<StatusCode, RespostaErro> {
    estado
        .tarefas
        .write()
        .await
        .remove(&id)
        .map(|_| StatusCode::NO_CONTENT)
        .ok_or_else(|| erro(StatusCode::NOT_FOUND, format!("Tarefa {id} não encontrada")))
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "API de exemplo em Rust",
        version = "0.1.0",
        description = "Cadastro de tarefas em memória, feito com axum e documentado com utoipa. \
                       Os dados somem quando a aplicação reinicia."
    ),
    paths(saude, listar, criar, obter, alterar, remover),
    components(schemas(Tarefa, NovaTarefa, AlteracaoTarefa, Erro, Saude)),
    tags(
        (name = "Tarefas", description = "Cadastro de tarefas"),
        (name = "Saúde", description = "Verificação de funcionamento")
    )
)]
struct ApiDoc;

/// Monta as rotas da API, a especificação OpenAPI e o Swagger UI.
fn aplicacao() -> Router {
    let estado = EstadoCompartilhado::default();
    Router::new()
        .route("/", get(|| async { Redirect::temporary("/swagger-ui/") }))
        .route("/health", get(saude))
        .route("/api/v1/tarefas", get(listar).post(criar))
        .route("/api/v1/tarefas/{id}", get(obter).patch(alterar).delete(remover))
        .with_state(estado)
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
}

/// Espera Ctrl+C ou SIGTERM (enviado pelo Docker ao parar o contêiner).
async fn sinal_de_desligamento() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sinal) => {
                sinal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        _ = ctrl_c => {},
        _ = term => {},
    }
}

#[tokio::main]
async fn main() {
    let porta: u16 = std::env::var("PORTA")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let endereco = SocketAddr::from(([0, 0, 0, 0], porta));
    let ouvinte = tokio::net::TcpListener::bind(endereco)
        .await
        .expect("não foi possível abrir a porta");
    println!("API ouvindo em {endereco}; Swagger UI em /swagger-ui/");
    axum::serve(ouvinte, aplicacao())
        .with_graceful_shutdown(sinal_de_desligamento())
        .await
        .expect("falha no servidor HTTP");
}

#[cfg(test)]
mod testes {
    use super::*;
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn chamar(app: &Router, metodo: &str, caminho: &str, corpo: Option<&str>) -> (StatusCode, String) {
        let mut requisicao = Request::builder().method(metodo).uri(caminho);
        if corpo.is_some() {
            requisicao = requisicao.header("content-type", "application/json");
        }
        let requisicao = requisicao
            .body(corpo.map(|c| Body::from(c.to_string())).unwrap_or_else(Body::empty))
            .unwrap();
        let resposta = app.clone().oneshot(requisicao).await.unwrap();
        let status = resposta.status();
        let bytes = resposta.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn saude_responde_up() {
        let app = aplicacao();
        let (status, corpo) = chamar(&app, "GET", "/health", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(corpo.contains("UP"));
    }

    #[tokio::test]
    async fn ciclo_completo_de_uma_tarefa() {
        let app = aplicacao();
        let (status, corpo) = chamar(&app, "POST", "/api/v1/tarefas", Some(r#"{"titulo":"  Estudar Rust  "}"#)).await;
        assert_eq!(status, StatusCode::CREATED);
        let criada: Tarefa = serde_json::from_str(&corpo).unwrap();
        assert_eq!(criada.titulo, "Estudar Rust");
        assert!(!criada.concluida);

        let caminho = format!("/api/v1/tarefas/{}", criada.id);
        let (status, corpo) = chamar(&app, "PATCH", &caminho, Some(r#"{"concluida":true}"#)).await;
        assert_eq!(status, StatusCode::OK);
        assert!(serde_json::from_str::<Tarefa>(&corpo).unwrap().concluida);

        let (status, corpo) = chamar(&app, "GET", "/api/v1/tarefas", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(serde_json::from_str::<Vec<Tarefa>>(&corpo).unwrap().len(), 1);

        let (status, _) = chamar(&app, "DELETE", &caminho, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, corpo) = chamar(&app, "GET", &caminho, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(corpo.contains("não encontrada"));
    }

    #[tokio::test]
    async fn titulo_vazio_e_recusado() {
        let app = aplicacao();
        let (status, corpo) = chamar(&app, "POST", "/api/v1/tarefas", Some(r#"{"titulo":"   "}"#)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(corpo.contains("mensagem"));
    }

    #[tokio::test]
    async fn swagger_e_especificacao_disponiveis() {
        let app = aplicacao();
        let (status, corpo) = chamar(&app, "GET", "/api-docs/openapi.json", None).await;
        assert_eq!(status, StatusCode::OK);
        let especificacao: serde_json::Value = serde_json::from_str(&corpo).unwrap();
        assert!(especificacao["paths"]["/api/v1/tarefas/{id}"].is_object());
        let (status, _) = chamar(&app, "GET", "/swagger-ui/", None).await;
        assert_eq!(status, StatusCode::OK);
    }
}
