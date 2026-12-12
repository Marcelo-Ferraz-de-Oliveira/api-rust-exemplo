//! Servidor do frontend: gera as páginas, atende as funções de servidor e entrega os arquivos
//! estáticos (.js, .wasm e .css) gerados pelo cargo-leptos.

/// Ponto de entrada do servidor (compilado só com a feature "ssr"). A macro #[tokio::main]
/// cria o runtime assíncrono do tokio e executa esta função dentro dele.
#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    // shell (documento HTML) e App (componente principal) vêm da biblioteca deste pacote.
    use api_rust_frontend::{shell, App};
    // Router: roteador HTTP do axum.
    use axum::Router;
    // get_configuration e LeptosOptions: configuração do Leptos.
    use leptos::prelude::*;
    // generate_route_list lista as rotas da aplicação; LeptosRoutes acrescenta ao Router o
    // método leptos_routes, que serve as páginas e as funções de servidor.
    use leptos_axum::{generate_route_list, LeptosRoutes};

    // Configuração lida do Cargo.toml (no desenvolvimento) ou das variáveis LEPTOS_* (em produção).
    let configuracao = get_configuration(None).expect("configuração do Leptos inválida");
    // Opções do Leptos: endereço, pasta dos arquivos públicos, nome dos arquivos gerados...
    let opcoes = configuracao.leptos_options;
    // Endereço (IP e porta) em que o servidor vai escutar.
    let endereco = opcoes.site_addr;
    // Rotas de página da aplicação (aqui, só a página principal).
    let rotas = generate_route_list(App);

    // Aplicação HTTP: páginas e funções de servidor do Leptos; o resto (arquivos de /pkg) é
    // servido da pasta pública, com página de erro do próprio Leptos se não existir.
    let aplicacao = Router::new()
        .leptos_routes(&opcoes, rotas, {
            // Cópia das opções para a função que gera cada página.
            let opcoes = opcoes.clone();
            move || shell(opcoes.clone())
        })
        .fallback(leptos_axum::file_and_error_handler(shell))
        .with_state(opcoes);

    // Socket TCP aberto no endereço configurado.
    let ouvinte = tokio::net::TcpListener::bind(&endereco)
        .await
        .expect("não foi possível abrir a porta");
    println!("Frontend ouvindo em http://{endereco}");
    axum::serve(ouvinte, aplicacao.into_make_service())
        .with_graceful_shutdown(sinal_de_desligamento())
        .await
        .expect("falha no servidor HTTP");
}

/// Espera Ctrl+C ou SIGTERM (enviado pelo Docker ao parar o contêiner) para encerrar o servidor
/// depois de terminar as requisições em andamento.
#[cfg(feature = "ssr")]
async fn sinal_de_desligamento() {
    // Tarefa que termina quando chega um Ctrl+C.
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    // Tarefa que termina quando chega um SIGTERM.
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

/// Sem a feature "ssr" (compilação para o navegador) não há servidor: o ponto de entrada no
/// navegador é a função hydrate da biblioteca.
#[cfg(not(feature = "ssr"))]
fn main() {}
