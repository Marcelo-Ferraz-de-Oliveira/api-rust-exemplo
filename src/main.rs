//! API REST de exemplo em Rust: cadastro de tarefas em memória, com documentação OpenAPI
//! gerada a partir do código (utoipa) e Swagger UI em `/swagger-ui/`.

// ---------------------------------------------------------------------------------------------
// Importações
// ---------------------------------------------------------------------------------------------

// Biblioteca padrão do Rust (std), que vem com a linguagem:
// - HashMap: dicionário chave → valor; guarda as tarefas pelo id.
// - SocketAddr: endereço de rede (IP + porta) em que o servidor escuta.
// - AtomicU64 e Ordering: contador numérico que várias tarefas concorrentes podem incrementar
//   com segurança, sem trava; Ordering define a garantia de ordem das operações na memória.
// - Arc: ponteiro com contagem de referências que permite compartilhar o mesmo dado entre
//   várias requisições ao mesmo tempo (Atomic Reference Counted).
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

// axum, o framework web:
// - Path: extrai parâmetros do caminho da URL (o {id} de /api/v1/tarefas/{id}).
// - State: dá ao handler acesso ao estado compartilhado da aplicação.
// - StatusCode: códigos de resposta HTTP (200, 201, 400, 404...).
// - Redirect: resposta que manda o navegador para outro endereço.
// - get: cria uma rota para o método GET (os outros métodos são encadeados: .post, .patch...).
// - Json: lê o corpo da requisição como JSON e também devolve respostas em JSON.
// - Router: o roteador, que liga cada caminho e método à função que o atende.
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Redirect,
    routing::get,
    Json, Router,
};
// serde: Serialize transforma a struct em JSON; Deserialize transforma JSON na struct.
use serde::{Deserialize, Serialize};
// tokio: RwLock é uma trava assíncrona que permite muitas leituras simultâneas ou uma escrita
// por vez, sem bloquear a thread enquanto espera.
use tokio::sync::RwLock;
// utoipa: OpenApi gera o documento OpenAPI da API; ToSchema descreve uma struct como esquema
// (modelo de dados) dentro desse documento.
use utoipa::{OpenApi, ToSchema};
// utoipa-swagger-ui: SwaggerUi monta as rotas que servem a interface web do Swagger.
use utoipa_swagger_ui::SwaggerUi;

// ---------------------------------------------------------------------------------------------
// Constantes
// ---------------------------------------------------------------------------------------------

/// Quantidade máxima de tarefas guardadas em memória. Como a API é pública, o limite impede que
/// alguém encha a memória do servidor criando tarefas sem parar.
const MAXIMO_TAREFAS: usize = 1000;
/// Tamanho máximo do título de uma tarefa, em caracteres.
const MAXIMO_TITULO: usize = 200;

// ---------------------------------------------------------------------------------------------
// Modelos de dados (o que entra e sai da API em JSON)
// ---------------------------------------------------------------------------------------------

/// Uma tarefa cadastrada. É o que a API devolve nas consultas.
/// Clone permite copiar a tarefa; Debug permite imprimi-la em logs e testes;
/// Serialize/Deserialize a convertem de e para JSON; ToSchema a descreve no Swagger.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Tarefa {
    /// Identificador único, gerado pela API em ordem crescente.
    #[schema(example = 1)]
    pub id: u64,
    /// Descrição curta da tarefa.
    #[schema(example = "Estudar Rust")]
    pub titulo: String,
    /// Indica se a tarefa já foi concluída (true) ou ainda está pendente (false).
    #[schema(example = false)]
    pub concluida: bool,
}

/// Corpo da requisição para criar uma tarefa (POST).
#[derive(Debug, Deserialize, ToSchema)]
pub struct NovaTarefa {
    /// Descrição da nova tarefa, de 1 a 200 caracteres (espaços nas pontas são descartados).
    #[schema(example = "Estudar Rust")]
    pub titulo: String,
}

/// Corpo da requisição para alterar uma tarefa (PATCH). Os campos são opcionais (Option):
/// o que não vier no JSON continua como está.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AlteracaoTarefa {
    /// Novo título, se for para trocar.
    #[schema(example = "Estudar Rust e axum")]
    pub titulo: Option<String>,
    /// Nova situação (concluída ou não), se for para trocar.
    #[schema(example = true)]
    pub concluida: Option<bool>,
}

/// Formato único das respostas de erro da API.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Erro {
    /// Explicação do erro em linguagem natural.
    #[schema(example = "Tarefa 42 não encontrada")]
    pub mensagem: String,
}

/// Resposta da verificação de saúde.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Saude {
    /// "UP" quando a aplicação está funcionando.
    #[schema(example = "UP")]
    pub status: String,
}

// ---------------------------------------------------------------------------------------------
// Estado da aplicação
// ---------------------------------------------------------------------------------------------

/// Dados mantidos enquanto a aplicação roda. Default cria o estado vazio
/// (sem tarefas e com o contador em zero).
#[derive(Default)]
struct Estado {
    /// Tarefas cadastradas, indexadas pelo id. O RwLock permite várias leituras
    /// simultâneas e uma escrita por vez, evitando que duas requisições corrompam o mapa.
    tarefas: RwLock<HashMap<u64, Tarefa>>,
    /// Último id usado. É atômico para que duas criações simultâneas nunca recebam o mesmo id.
    ultimo_id: AtomicU64,
}

/// Estado compartilhado entre todas as requisições: o Arc deixa cada handler segurar
/// uma referência para o mesmo Estado.
type EstadoCompartilhado = Arc<Estado>;
/// Resposta de erro padrão dos handlers: o código HTTP e o corpo JSON com a mensagem.
type RespostaErro = (StatusCode, Json<Erro>);

// ---------------------------------------------------------------------------------------------
// Funções auxiliares
// ---------------------------------------------------------------------------------------------

/// Monta uma resposta de erro com o código HTTP e a mensagem informados.
/// `impl Into<String>` aceita tanto texto fixo (&str) quanto texto montado (String).
fn erro(status: StatusCode, mensagem: impl Into<String>) -> RespostaErro {
    (status, Json(Erro { mensagem: mensagem.into() }))
}

/// Confere se o título é válido (1 a 200 caracteres depois de tirar os espaços das pontas).
/// Devolve o título limpo, ou um erro 400 pronto para ser enviado ao cliente.
fn validar_titulo(titulo: &str) -> Result<String, RespostaErro> {
    // Título sem os espaços do começo e do fim.
    let titulo = titulo.trim();
    // Quantidade de caracteres (chars conta letras acentuadas como um caractere só, ao contrário
    // de len, que conta bytes).
    let tamanho = titulo.chars().count();
    if tamanho == 0 || tamanho > MAXIMO_TITULO {
        return Err(erro(
            StatusCode::BAD_REQUEST,
            format!("O título deve ter de 1 a {MAXIMO_TITULO} caracteres"),
        ));
    }
    Ok(titulo.to_string())
}

// ---------------------------------------------------------------------------------------------
// Handlers: as funções que atendem cada rota. O atributo #[utoipa::path] descreve a rota no
// documento OpenAPI (método, caminho, parâmetros e respostas possíveis), e é isso que aparece
// no Swagger.
// ---------------------------------------------------------------------------------------------

/// GET /health: verificação de saúde, usada pelo Docker e pelo proxy para saber se a
/// aplicação está no ar.
#[utoipa::path(get, path = "/health", tag = "Saúde",
    responses((status = 200, description = "Aplicação no ar", body = Saude)))]
async fn saude() -> Json<Saude> {
    Json(Saude { status: "UP".into() })
}

/// GET /api/v1/tarefas: lista todas as tarefas, em ordem de criação (id crescente).
#[utoipa::path(get, path = "/api/v1/tarefas", tag = "Tarefas",
    responses((status = 200, description = "Lista de tarefas", body = [Tarefa])))]
async fn listar(State(estado): State<EstadoCompartilhado>) -> Json<Vec<Tarefa>> {
    // Cópia das tarefas tirada com a trava de leitura (o HashMap não guarda ordem).
    let mut tarefas: Vec<Tarefa> = estado.tarefas.read().await.values().cloned().collect();
    // Ordena pelo id para a resposta sair sempre na mesma ordem.
    tarefas.sort_by_key(|t| t.id);
    Json(tarefas)
}

/// POST /api/v1/tarefas: cria uma tarefa com o título informado e devolve 201 com a tarefa.
#[utoipa::path(post, path = "/api/v1/tarefas", tag = "Tarefas", request_body = NovaTarefa,
    responses(
        (status = 201, description = "Tarefa criada", body = Tarefa),
        (status = 400, description = "Título inválido", body = Erro),
        (status = 409, description = "Limite de tarefas atingido", body = Erro)))]
async fn criar(
    State(estado): State<EstadoCompartilhado>,
    Json(nova): Json<NovaTarefa>,
) -> Result<(StatusCode, Json<Tarefa>), RespostaErro> {
    // Título validado; o operador ? devolve o erro 400 direto ao cliente se for inválido.
    let titulo = validar_titulo(&nova.titulo)?;
    // Trava de escrita no mapa de tarefas, mantida até o fim da função.
    let mut tarefas = estado.tarefas.write().await;
    if tarefas.len() >= MAXIMO_TAREFAS {
        return Err(erro(
            StatusCode::CONFLICT,
            format!("Limite de {MAXIMO_TAREFAS} tarefas atingido; remova alguma antes de criar outra"),
        ));
    }
    // Próximo id: fetch_add soma 1 ao contador e devolve o valor anterior, por isso o + 1.
    let id = estado.ultimo_id.fetch_add(1, Ordering::SeqCst) + 1;
    // A nova tarefa começa sempre pendente.
    let tarefa = Tarefa { id, titulo, concluida: false };
    tarefas.insert(id, tarefa.clone());
    Ok((StatusCode::CREATED, Json(tarefa)))
}

/// GET /api/v1/tarefas/{id}: busca uma tarefa pelo id; responde 404 se ela não existir.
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

/// PATCH /api/v1/tarefas/{id}: altera o título e/ou a situação de uma tarefa.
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
    // Novo título já validado, ou None se o cliente não mandou título. A validação acontece
    // antes de pegar a trava, para não segurá-la à toa.
    let titulo = alteracao.titulo.as_deref().map(validar_titulo).transpose()?;
    // Trava de escrita no mapa de tarefas.
    let mut tarefas = estado.tarefas.write().await;
    // Referência mutável à tarefa dentro do mapa; se o id não existir, responde 404.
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

/// DELETE /api/v1/tarefas/{id}: remove uma tarefa; responde 204 (sem corpo) ou 404.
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

// ---------------------------------------------------------------------------------------------
// Documentação OpenAPI e montagem da aplicação
// ---------------------------------------------------------------------------------------------

/// Documento OpenAPI da API. O derive OpenApi junta as informações gerais, as rotas (paths)
/// e os modelos de dados (schemas) num único documento, servido em /api-docs/openapi.json.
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

/// Monta a aplicação: cria o estado vazio, liga cada rota ao seu handler e acrescenta o
/// Swagger UI e a especificação OpenAPI. Separada do main para ser usada também nos testes.
fn aplicacao() -> Router {
    // Estado compartilhado, começando sem tarefas.
    let estado = EstadoCompartilhado::default();
    Router::new()
        // A raiz redireciona para o Swagger, para facilitar quem abre só o endereço do site.
        .route("/", get(|| async { Redirect::temporary("/swagger-ui/") }))
        .route("/health", get(saude))
        .route("/api/v1/tarefas", get(listar).post(criar))
        .route("/api/v1/tarefas/{id}", get(obter).patch(alterar).delete(remover))
        // Entrega o estado a todos os handlers acima.
        .with_state(estado)
        // Rotas do Swagger UI (/swagger-ui/) e do documento OpenAPI (/api-docs/openapi.json).
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
}

/// Espera o sinal para desligar: Ctrl+C no terminal ou SIGTERM (enviado pelo Docker ao parar
/// o contêiner). Enquanto espera, o servidor continua atendendo; depois do sinal, ele termina
/// as requisições em andamento e encerra (desligamento gracioso).
async fn sinal_de_desligamento() {
    // Tarefa que termina quando chega um Ctrl+C.
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    // Tarefa que termina quando chega um SIGTERM; se não for possível escutar esse sinal,
    // ela fica pendente para sempre e só o Ctrl+C vale.
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sinal) => {
                sinal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    // Termina quando o primeiro dos dois sinais chegar.
    tokio::select! {
        _ = ctrl_c => {},
        _ = term => {},
    }
}

/// Verificação de saúde feita pelo próprio executável, usada pelo HEALTHCHECK do Docker.
/// A imagem é `scratch` (vazia, sem shell, wget ou curl), então o contêiner roda
/// `/api saude`, que chama GET /health na porta local e diz se a resposta foi 200.
/// Usa só a biblioteca padrão, com conexão TCP e uma requisição HTTP escrita à mão.
fn api_esta_saudavel(porta: u16) -> bool {
    // Read e Write: métodos para ler e escrever na conexão TCP.
    use std::io::{Read, Write};
    // Duration: tempo limite de cada etapa; TcpStream: conexão TCP de cliente.
    use std::{net::TcpStream, time::Duration};

    // Tempo máximo para conectar, enviar e receber, para o teste nunca ficar preso.
    let limite = Duration::from_secs(2);
    // Endereço local da API, na mesma porta em que o servidor escuta.
    let endereco = SocketAddr::from(([127, 0, 0, 1], porta));
    // Etapas do teste; qualquer erro de rede vira "não saudável".
    let resultado = (|| -> std::io::Result<bool> {
        // Conexão com a API.
        let mut conexao = TcpStream::connect_timeout(&endereco, limite)?;
        conexao.set_read_timeout(Some(limite))?;
        conexao.set_write_timeout(Some(limite))?;
        conexao.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
        // Resposta HTTP completa, como texto.
        let mut resposta = String::new();
        conexao.read_to_string(&mut resposta)?;
        Ok(resposta.starts_with("HTTP/1.1 200"))
    })();
    matches!(resultado, Ok(true))
}

/// Ponto de entrada do programa. A macro #[tokio::main] cria o runtime assíncrono do tokio
/// e executa esta função dentro dele. Com o argumento `saude`, só faz a verificação de saúde
/// e termina com código 0 (saudável) ou 1 (com problema).
#[tokio::main]
async fn main() {
    // Porta HTTP, lida da variável de ambiente PORTA; usa 8080 se ela não existir ou for inválida.
    let porta: u16 = std::env::var("PORTA")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    // Primeiro argumento da linha de comando, se houver (por exemplo, "saude").
    let comando = std::env::args().nth(1);
    if comando.as_deref() == Some("saude") {
        std::process::exit(if api_esta_saudavel(porta) { 0 } else { 1 });
    }
    // Endereço em que o servidor escuta: todas as interfaces de rede (0.0.0.0) na porta escolhida.
    let endereco = SocketAddr::from(([0, 0, 0, 0], porta));
    // Socket TCP aberto nesse endereço, pronto para receber conexões.
    let ouvinte = tokio::net::TcpListener::bind(endereco)
        .await
        .expect("não foi possível abrir a porta");
    println!("API ouvindo em {endereco}; Swagger UI em /swagger-ui/");
    // Inicia o servidor HTTP e o mantém rodando até o sinal de desligamento.
    axum::serve(ouvinte, aplicacao())
        .with_graceful_shutdown(sinal_de_desligamento())
        .await
        .expect("falha no servidor HTTP");
}

// ---------------------------------------------------------------------------------------------
// Testes (executados com `cargo test`; não entram no executável final)
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
mod testes {
    // Traz para os testes tudo o que foi definido acima.
    use super::*;
    // Body: corpo de uma requisição HTTP; Request: construtor de requisições.
    use axum::{body::Body, http::Request};
    // BodyExt: acrescenta o método collect, que junta o corpo da resposta em bytes.
    use http_body_util::BodyExt;
    // ServiceExt: acrescenta o método oneshot, que envia uma requisição direto ao roteador.
    use tower::ServiceExt;

    /// Envia uma requisição à aplicação, sem rede, e devolve o código HTTP e o corpo como texto.
    /// `corpo` é o JSON a enviar, ou None para requisição sem corpo.
    async fn chamar(app: &Router, metodo: &str, caminho: &str, corpo: Option<&str>) -> (StatusCode, String) {
        // Construtor da requisição com método e caminho.
        let mut requisicao = Request::builder().method(metodo).uri(caminho);
        if corpo.is_some() {
            requisicao = requisicao.header("content-type", "application/json");
        }
        // Requisição pronta, com o corpo JSON ou vazia.
        let requisicao = requisicao
            .body(corpo.map(|c| Body::from(c.to_string())).unwrap_or_else(Body::empty))
            .unwrap();
        // Resposta da aplicação (o clone reaproveita o mesmo estado entre chamadas).
        let resposta = app.clone().oneshot(requisicao).await.unwrap();
        // Código HTTP da resposta.
        let status = resposta.status();
        // Corpo inteiro da resposta em bytes.
        let bytes = resposta.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    /// A rota de saúde responde 200 com "UP".
    #[tokio::test]
    async fn saude_responde_up() {
        // Aplicação nova, com estado vazio.
        let app = aplicacao();
        // Código e corpo da resposta de /health.
        let (status, corpo) = chamar(&app, "GET", "/health", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(corpo.contains("UP"));
    }

    /// Cria, conclui, lista, remove e confere que a tarefa removida não existe mais.
    #[tokio::test]
    async fn ciclo_completo_de_uma_tarefa() {
        // Aplicação nova, com estado vazio.
        let app = aplicacao();
        // Resposta da criação; os espaços nas pontas do título devem ser removidos.
        let (status, corpo) = chamar(&app, "POST", "/api/v1/tarefas", Some(r#"{"titulo":"  Estudar Rust  "}"#)).await;
        assert_eq!(status, StatusCode::CREATED);
        // Tarefa criada, lida do JSON da resposta.
        let criada: Tarefa = serde_json::from_str(&corpo).unwrap();
        assert_eq!(criada.titulo, "Estudar Rust");
        assert!(!criada.concluida);

        // Caminho da tarefa criada, usado nas chamadas seguintes.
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

    /// Um título só com espaços é recusado com 400 e mensagem de erro.
    #[tokio::test]
    async fn titulo_vazio_e_recusado() {
        // Aplicação nova, com estado vazio.
        let app = aplicacao();
        // Código e corpo da tentativa de criar uma tarefa sem título.
        let (status, corpo) = chamar(&app, "POST", "/api/v1/tarefas", Some(r#"{"titulo":"   "}"#)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(corpo.contains("mensagem"));
    }

    /// A especificação OpenAPI e o Swagger UI estão disponíveis.
    #[tokio::test]
    async fn swagger_e_especificacao_disponiveis() {
        // Aplicação nova, com estado vazio.
        let app = aplicacao();
        // Código e corpo do documento OpenAPI.
        let (status, corpo) = chamar(&app, "GET", "/api-docs/openapi.json", None).await;
        assert_eq!(status, StatusCode::OK);
        // Documento OpenAPI lido como JSON genérico, para conferir se a rota com {id} está nele.
        let especificacao: serde_json::Value = serde_json::from_str(&corpo).unwrap();
        assert!(especificacao["paths"]["/api/v1/tarefas/{id}"].is_object());
        let (status, _) = chamar(&app, "GET", "/swagger-ui/", None).await;
        assert_eq!(status, StatusCode::OK);
    }
}
