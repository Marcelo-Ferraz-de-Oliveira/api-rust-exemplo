//! Frontend da API de tarefas, escrito só em Rust com o Leptos.
//!
//! A interface é montada com a sintaxe de funções do Leptos (`html::div().child(...)`), sem
//! arquivos HTML, CSS ou JavaScript escritos à mão. A aparência vem das classes do Tailwind CSS e
//! dos componentes do daisyUI (`btn`, `card`, `alert`...), escritas como texto no código.
//! As chamadas à API passam por funções de servidor: o navegador chama o servidor do frontend,
//! que chama a API pela rede interna.

// leptos::ev: tipos dos eventos do navegador (clique, envio de formulário, digitação...).
// leptos::html: funções que criam os elementos da página (div, form, input, button...).
// leptos::prelude: o essencial do Leptos (sinais, ações, recursos, componentes, IntoView...).
use leptos::{ev, html, prelude::*};
// serde: Serialize/Deserialize convertem a Tarefa entre struct e JSON.
use serde::{Deserialize, Serialize};

/// Endereço do Swagger da API, mostrado como link no cabeçalho da página.
const ENDERECO_SWAGGER: &str = "https://rust.srv684043.hstgr.cloud/swagger-ui/";

/// Uma tarefa, no mesmo formato JSON devolvido pela API.
/// Clone permite copiar; PartialEq permite comparar; Debug permite imprimir em logs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tarefa {
    /// Identificador gerado pela API.
    pub id: u64,
    /// Descrição curta da tarefa.
    pub titulo: String,
    /// Se a tarefa já foi concluída.
    pub concluida: bool,
}

// ---------------------------------------------------------------------------------------------
// Cliente da API (só existe no servidor do frontend)
// ---------------------------------------------------------------------------------------------

/// Funções que fazem as chamadas HTTP para a API de tarefas. O atributo cfg faz este módulo
/// ser compilado só no servidor: o WebAssembly do navegador nunca fala direto com a API.
#[cfg(feature = "ssr")]
mod cliente_api {
    // ServerFnError: tipo de erro devolvido pelas funções de servidor ao navegador.
    use leptos::prelude::ServerFnError;
    // DeserializeOwned: qualquer tipo que pode ser lido de JSON; Serialize: escrito em JSON.
    use serde::{de::DeserializeOwned, Deserialize, Serialize};
    // OnceLock: guarda um valor criado uma única vez (o cliente HTTP); Duration: tempo limite.
    use std::{sync::OnceLock, time::Duration};

    /// Corpo enviado para criar uma tarefa.
    #[derive(Serialize)]
    pub struct NovaTarefa<'a> {
        /// Título da nova tarefa.
        pub titulo: &'a str,
    }

    /// Corpo enviado para marcar ou desmarcar uma tarefa como concluída.
    #[derive(Serialize)]
    pub struct Alteracao {
        /// Nova situação da tarefa.
        pub concluida: bool,
    }

    /// Formato de erro da API ({"mensagem": "..."}).
    #[derive(Deserialize)]
    struct Erro {
        /// Explicação do erro dada pela API.
        mensagem: String,
    }

    /// Monta o endereço completo de um caminho da API. A base vem da variável de ambiente
    /// API_URL (na VPS, o nome do contêiner da API na rede do Docker).
    pub fn url(caminho: &str) -> String {
        // Endereço base da API, sem barra no fim.
        let base = std::env::var("API_URL").unwrap_or_else(|_| "http://localhost:8080".into());
        format!("{}{caminho}", base.trim_end_matches('/'))
    }

    /// Cliente HTTP compartilhado por todas as chamadas, criado na primeira vez em que é usado.
    /// Reaproveitar o cliente mantém as conexões abertas e evita recriá-las a cada requisição.
    pub fn cliente() -> &'static reqwest::Client {
        // Guarda do cliente, inicializada uma única vez para o processo inteiro.
        static CLIENTE: OnceLock<reqwest::Client> = OnceLock::new();
        CLIENTE.get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .expect("não foi possível criar o cliente HTTP")
        })
    }

    /// Confere a resposta da API: devolve a resposta se o código for de sucesso; senão,
    /// devolve um erro com a mensagem que a API mandou.
    pub async fn conferir(
        resposta: Result<reqwest::Response, reqwest::Error>,
    ) -> Result<reqwest::Response, ServerFnError> {
        // Resposta recebida, ou erro se a API não respondeu.
        let resposta = resposta.map_err(|e| ServerFnError::new(format!("A API não respondeu: {e}")))?;
        if resposta.status().is_success() {
            return Ok(resposta);
        }
        // Código HTTP de erro, usado na mensagem quando a API não manda o JSON de erro.
        let status = resposta.status();
        // Mensagem de erro enviada pela API, ou uma mensagem genérica com o código.
        let mensagem = resposta
            .json::<Erro>()
            .await
            .map(|erro| erro.mensagem)
            .unwrap_or_else(|_| format!("A API respondeu {status}"));
        Err(ServerFnError::new(mensagem))
    }

    /// Confere a resposta e lê o corpo JSON como o tipo pedido (por exemplo, Vec<Tarefa>).
    pub async fn json<T: DeserializeOwned>(
        resposta: Result<reqwest::Response, reqwest::Error>,
    ) -> Result<T, ServerFnError> {
        conferir(resposta)
            .await?
            .json::<T>()
            .await
            .map_err(|e| ServerFnError::new(format!("Resposta inválida da API: {e}")))
    }
}

// ---------------------------------------------------------------------------------------------
// Funções de servidor: o navegador as chama por HTTP (POST /api/...), e o corpo de cada uma
// roda no servidor do frontend. A macro #[server] gera as duas pontas automaticamente.
// ---------------------------------------------------------------------------------------------

/// Busca a lista de tarefas na API.
#[server]
pub async fn listar_tarefas() -> Result<Vec<Tarefa>, ServerFnError> {
    use cliente_api::{cliente, json, url};
    json(cliente().get(url("/api/v1/tarefas")).send().await).await
}

/// Cria uma tarefa com o título informado.
#[server]
pub async fn criar_tarefa(titulo: String) -> Result<Tarefa, ServerFnError> {
    use cliente_api::{cliente, json, url, NovaTarefa};
    json(
        cliente()
            .post(url("/api/v1/tarefas"))
            .json(&NovaTarefa { titulo: &titulo })
            .send()
            .await,
    )
    .await
}

/// Marca (true) ou desmarca (false) uma tarefa como concluída.
#[server]
pub async fn alterar_tarefa(id: u64, concluida: bool) -> Result<Tarefa, ServerFnError> {
    use cliente_api::{cliente, json, url, Alteracao};
    json(
        cliente()
            .patch(url(&format!("/api/v1/tarefas/{id}")))
            .json(&Alteracao { concluida })
            .send()
            .await,
    )
    .await
}

/// Remove uma tarefa.
#[server]
pub async fn remover_tarefa(id: u64) -> Result<(), ServerFnError> {
    use cliente_api::{cliente, conferir, url};
    conferir(cliente().delete(url(&format!("/api/v1/tarefas/{id}"))).send().await).await?;
    Ok(())
}

/// Extrai o texto que deve aparecer para o usuário a partir de um erro de função de servidor.
/// Para erros vindos da API, é a própria mensagem dela; para os demais, a descrição do erro.
fn mensagem(erro: &ServerFnError) -> String {
    match erro {
        ServerFnError::ServerError(texto) => texto.clone(),
        outro => outro.to_string(),
    }
}

// ---------------------------------------------------------------------------------------------
// Interface
// ---------------------------------------------------------------------------------------------

/// Página inteira (o documento HTML), gerada pelo servidor. Equivale a um index.html, mas
/// escrita em Rust: idioma, metadados, título, folha de estilo gerada pelo Tailwind, scripts
/// de hidratação do Leptos e o componente App no corpo.
#[cfg(feature = "ssr")]
pub fn shell(opcoes: LeptosOptions) -> impl IntoView {
    // HydrationScripts: componente que inclui o .js e o .wasm gerados, que tornam a página
    // interativa no navegador; HydrationScriptsProps: os parâmetros desse componente.
    use leptos::hydration::{HydrationScripts, HydrationScriptsProps};
    // Endereço do CSS gerado pelo Tailwind, montado a partir das opções do Leptos.
    let folha_de_estilo = format!("/{}/{}.css", opcoes.site_pkg_dir, opcoes.output_name);
    (
        leptos::tachys::html::doctype("html"),
        // data-theme escolhe o tema do daisyUI.
        html::html().attr("lang", "pt-BR").attr("data-theme", "light").child((
            html::head().child((
                html::meta().attr("charset", "utf-8"),
                html::meta()
                    .attr("name", "viewport")
                    .attr("content", "width=device-width, initial-scale=1"),
                html::title().child("Tarefas - frontend em Rust"),
                html::link().attr("rel", "stylesheet").attr("href", folha_de_estilo),
                HydrationScripts(HydrationScriptsProps::builder().options(opcoes).build()),
            )),
            html::body().class("min-h-screen bg-base-200").child(App()),
        )),
    )
}

/// Componente principal: cabeçalho, formulário de nova tarefa, avisos de erro e lista.
#[component]
pub fn App() -> impl IntoView {
    // Ações ligadas às funções de servidor. Cada ação guarda se está em andamento (pending),
    // o último resultado (value) e quantas vezes terminou (version).
    let criar = ServerAction::<CriarTarefa>::new();
    let alterar = ServerAction::<AlterarTarefa>::new();
    let remover = ServerAction::<RemoverTarefa>::new();

    // Texto digitado no campo de nova tarefa (leitura: titulo; escrita: definir_titulo).
    let (titulo, definir_titulo) = signal(String::new());
    // Último erro a mostrar ao usuário, ou None quando não há erro.
    let (aviso, definir_aviso) = signal(None::<String>);

    // Lista de tarefas, buscada no navegador. Ela é buscada de novo sempre que uma das ações
    // termina, porque a leitura das versões das ações faz parte da busca.
    let tarefas = LocalResource::new(move || {
        criar.version().get();
        alterar.version().get();
        remover.version().get();
        listar_tarefas()
    });

    // Efeitos: reagem ao resultado das ações. Um erro vira aviso; ao criar com sucesso, o campo
    // de texto é limpo.
    Effect::new(move |_| match criar.value().get() {
        Some(Ok(_)) => definir_titulo.set(String::new()),
        Some(Err(erro)) => definir_aviso.set(Some(mensagem(&erro))),
        None => {}
    });
    Effect::new(move |_| {
        if let Some(Err(erro)) = alterar.value().get() {
            definir_aviso.set(Some(mensagem(&erro)));
        }
    });
    Effect::new(move |_| {
        if let Some(Err(erro)) = remover.value().get() {
            definir_aviso.set(Some(mensagem(&erro)));
        }
    });

    // Cabeçalho com o nome do sistema e o link para o Swagger da API (componente navbar).
    let cabecalho = html::header().class("navbar bg-primary text-primary-content shadow").child((
        html::div().class("flex-1 px-2 text-xl font-bold").child("Tarefas"),
        html::a()
            .class("link link-hover text-primary-content px-2")
            .attr("href", ENDERECO_SWAGGER)
            .attr("target", "_blank")
            .attr("rel", "noopener")
            .child("API no Swagger"),
    ));

    // Formulário de nova tarefa: campo de texto e botão (componentes input e btn, agrupados com join).
    let formulario = html::form()
        .class("join w-full")
        .on(ev::submit, move |evento| {
            // Impede o envio tradicional do formulário, que recarregaria a página.
            evento.prevent_default();
            definir_aviso.set(None);
            criar.dispatch(CriarTarefa { titulo: titulo.get_untracked() });
        })
        .child((
            html::input()
                .class("input input-bordered join-item w-full")
                .attr("type", "text")
                .attr("maxlength", "200")
                .attr("placeholder", "O que precisa ser feito?")
                .attr("aria-label", "Nova tarefa")
                .prop("value", move || titulo.get())
                .on(ev::input, move |evento| definir_titulo.set(event_target_value(&evento))),
            html::button()
                .class("btn btn-primary join-item")
                .attr("type", "submit")
                .prop("disabled", move || criar.pending().get())
                .child("Adicionar"),
        ));

    // Aviso de erro (componente alert), mostrado só quando há erro.
    let alerta = move || {
        aviso.get().map(|texto| {
            html::div().class("alert alert-error").attr("role", "alert").child((
                html::span().child(texto),
                html::button()
                    .class("btn btn-sm btn-ghost")
                    .attr("type", "button")
                    .on(ev::click, move |_| definir_aviso.set(None))
                    .child("Fechar"),
            ))
        })
    };

    // Lista de tarefas: carregando, vazia, com itens ou com erro de carregamento.
    let lista = move || match tarefas.get() {
        None => html::div()
            .class("flex justify-center p-6")
            .child(html::span().class("loading loading-spinner loading-md"))
            .into_any(),
        Some(Err(erro)) => html::div()
            .class("alert alert-warning")
            .child(format!("Não foi possível carregar as tarefas: {}", mensagem(&erro)))
            .into_any(),
        Some(Ok(lista)) if lista.is_empty() => html::p()
            .class("text-center opacity-60 p-6")
            .child("Nenhuma tarefa cadastrada.")
            .into_any(),
        Some(Ok(lista)) => {
            // Quantidade de tarefas concluídas, para o resumo.
            let concluidas = lista.iter().filter(|t| t.concluida).count();
            // Quantidade total de tarefas.
            let total = lista.len();
            (
                html::p()
                    .class("text-sm opacity-70")
                    .child(format!("{concluidas} de {total} concluída(s)")),
                html::ul()
                    .class("list bg-base-100 rounded-box")
                    .child(
                        lista
                            .into_iter()
                            .map(|tarefa| item(tarefa, alterar, remover, definir_aviso))
                            .collect_view(),
                    ),
            )
                .into_any()
        }
    };

    // Página: cabeçalho e um cartão (componente card) com o formulário, o aviso e a lista.
    html::div().child((
        cabecalho,
        html::main().class("max-w-2xl mx-auto p-4").child(
            html::div().class("card bg-base-100 shadow").child(
                html::div().class("card-body gap-4").child((
                    html::h1().class("card-title").child("Minhas tarefas"),
                    formulario,
                    alerta,
                    lista,
                )),
            ),
        ),
    ))
}

/// Uma linha da lista: caixa de seleção para concluir, título (riscado quando concluído) e
/// botão para remover. Recebe as ações para disparar alterações e o sinal para limpar o aviso.
fn item(
    tarefa: Tarefa,
    alterar: ServerAction<AlterarTarefa>,
    remover: ServerAction<RemoverTarefa>,
    definir_aviso: WriteSignal<Option<String>>,
) -> impl IntoView {
    // Campos da tarefa separados, para uso nos eventos e na exibição.
    let Tarefa { id, titulo, concluida } = tarefa;
    // Rótulo acessível do botão de remover, com o título da tarefa.
    let rotulo_remover = format!("Remover {titulo}");
    // Classes do título: riscado e mais claro quando a tarefa está concluída.
    let classe_titulo = if concluida { "list-col-grow line-through opacity-50" } else { "list-col-grow" };
    html::li().class("list-row items-center").child((
        html::input()
            .class("checkbox checkbox-primary")
            .attr("type", "checkbox")
            .attr("aria-label", "Concluída")
            .prop("checked", concluida)
            .on(ev::change, move |_| {
                definir_aviso.set(None);
                alterar.dispatch(AlterarTarefa { id, concluida: !concluida });
            }),
        html::span().class(classe_titulo).child(titulo),
        html::button()
            .class("btn btn-sm btn-ghost text-error")
            .attr("type", "button")
            .attr("aria-label", rotulo_remover)
            .on(ev::click, move |_| {
                definir_aviso.set(None);
                remover.dispatch(RemoverTarefa { id });
            })
            .child("Remover"),
    ))
}

/// Ponto de entrada no navegador: chamado pelo JavaScript gerado assim que o WebAssembly
/// carrega. Liga a interatividade (eventos, sinais) ao HTML que o servidor já enviou.
#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    // Faz os pânicos do Rust aparecerem com mensagem legível no console do navegador.
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(App);
}
