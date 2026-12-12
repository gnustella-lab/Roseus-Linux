//! roseus-disk — uso de disco e onde os arquivos ocupam espaço.
//!
//! Substitui o `baobab` no metapacote `roseus-desktop`. O `baobab` mostra um
//! treemap de pastas; aqui a pergunta é mais estreita e mais honesta: "o que
//! está ocupando o meu disco?", com uma varredura que o usuário dispara e
//! acompanha, em vez de abrir sozinha ao iniciar.
//!
//! Decisões que valem explicar:
//!
//! - **Varredura em thread separada, resultado pela main loop.** Diferente do
//!   monitor (que só lê contadores baratos a cada 2 s), varrer a árvore de um
//!   diretório pode levar minutos. Fazer isso na main loop congelaria a janela.
//!   A thread manda progresso por `glib::MainContext::invoke`.
//! - **Não seguimos symlink.** Um link para `/` transformaria uma varredura de
//!   100 MB numa varredura do disco inteiro, e um link circular nunca
//!   terminaria. `read_dir` + `file_type()` (que é `lstat`) resolve: symlink é
//!   contado como o tamanho do próprio link.
//! - **Pasta com erro de permissão é pulada, não derruba a varredura.** Rodando
//!   como usuário comum, `/root` e `/proc/*/root` dão EACCES. O caminho certo é
//!   ignorar e somar o que deu, não abortar e mostrar nada.
//! - **O limite de profundidade é explícito.** Sem ele, uma árvore grande gasta
//!   mais tempo montando a lista do que varrendo. 4 níveis respondem "qual pasta
//!   está grande" no caso comum, que é a pergunta.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;

use adw::prelude::*;
// `glib` e `gio` vem do gtk4: sao re-exportados na mesma versao que o gtk4 usa.
// Declarar as crates direto no Cargo.toml arrisca fixar versao divergente.
use gtk::{gio, glib};
use sysinfo::Disks;

mod theme;

/// Profundidade máxima da árvore mostrada na lista.
const PROFUNDIDADE: usize = 4;
/// Quantos itens a lista mostra ao fim.
const TOP_N: usize = 30;

fn main() -> glib::ExitCode {
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--version" | "-v" => {
                println!("roseus-disk {}", env!("CARGO_PKG_VERSION"));
                return glib::ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                println!("Uso: roseus-disk

Abre o Uso de Disco da Roseus Linux.");
                return glib::ExitCode::SUCCESS;
            }
            _ => {}
        }
    }

    let app = adw::Application::builder()
        .application_id("org.roseus.Disk")
        .build();
    app.connect_activate(construir_ui);
    app.run()
}

fn gib(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GiB", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
    } else if bytes >= 1024 * 1024 {
        format!("{:.0} MiB", bytes as f64 / 1024.0 / 1024.0)
    } else {
        format!("{:.0} KiB", bytes as f64 / 1024.0)
    }
}

/// Resultado parcial da varredura de uma entrada de primeiro nível.
struct Achado {
    caminho: PathBuf,
    bytes: u64,
}

/// O que a thread de varredura manda para a main loop. Só dados: nenhum widget
/// atravessa a fronteira de thread (widgets GTK não são `Send`).
enum Mensagem {
    Progresso(u64, String),
    Erro(String),
    Pronto(Vec<Achado>),
}

/// Varre `caminho` somando tamanhos, sem seguir symlink.
///
/// `vistos` deduplica por inode: o cargo cria **hardlink** do binário para
/// `target/release/` e para `target/release/build/…/out/`, e somar os dois
/// conta o mesmo arquivo duas vezes. O `du` deduplica; uma varredura ingênua
/// não. Num `target/` de Rust a diferença passa de 20 MB — e a pessoa vê um
/// número que não bate com o do gerenciador de arquivos.
fn varrer(
    caminho: &Path,
    profundidade: usize,
    cancelar: &Arc<AtomicBool>,
    vistos: &mut std::collections::HashSet<u64>,
) -> u64 {
    if cancelar.load(Ordering::Relaxed) {
        return 0;
    }
    let meta = match fs::symlink_metadata(caminho) {
        Ok(m) => m,
        Err(_) => return 0, // permissao negada, arquivo sumiu no meio: ignora
    };
    let tipo = meta.file_type();

    // symlink: conta o tamanho do link e NAO desce. Seguir link pode virar
    // varredura do disco inteiro ou loop infinito.
    if tipo.is_symlink() {
        return meta.len();
    }
    if tipo.is_file() {
        // no Linux o campo 1 de `MetadataExt::ino` é o inode. Se já somamos
        // esse inode, este caminho é um hardlink e não ocupa espaço novo.
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if !vistos.insert(meta.ino()) {
                return 0;
            }
        }
        return meta.len();
    }
    if !tipo.is_dir() {
        return 0;
    }

    let mut total = 0u64;
    let entradas = match fs::read_dir(caminho) {
        Ok(e) => e,
        Err(_) => return 0,
    };
    for entrada in entradas.flatten() {
        if cancelar.load(Ordering::Relaxed) {
            break;
        }
        let p = entrada.path();
        if profundidade == 0 {
            // no limite: soma o tamanho direto dos arquivos, sem descer mais
            if let Ok(m) = fs::symlink_metadata(&p) {
                if m.is_file() {
                    total = total.saturating_add(m.len());
                }
            }
        } else {
            total = total.saturating_add(varrer(&p, profundidade - 1, cancelar, vistos));
        }
    }
    total
}

fn construir_ui(app: &adw::Application) {
    theme::install();

    let janela = adw::ApplicationWindow::builder()
        .application(app)
        .title("Uso de Disco")
        .default_width(760)
        .default_height(620)
        .build();

    let cabecalho = adw::HeaderBar::new();
    let titulo = adw::WindowTitle::new("Uso de Disco", "Roseus Linux");
    cabecalho.set_title_widget(Some(&titulo));

    // Discos: leitura barata, pode ser sincrona.
    let grupo_discos = adw::PreferencesGroup::builder().title("Discos").build();
    let caixa_discos = gtk::Box::new(gtk::Orientation::Vertical, 6);
    grupo_discos.add(&caixa_discos);

    // Escolha da pasta: um botão que abre o seletor nativo, em vez de campo de
    // texto. Quem usa não sabe o caminho de cabeça.
    let grupo_alvo = adw::PreferencesGroup::builder()
        .title("Pasta a analisar")
        .build();
    let linha_alvo = adw::ActionRow::builder()
        .title("Nenhuma pasta escolhida")
        .subtitle("Escolha onde procurar os arquivos grandes")
        .build();
    let botao_escolher = gtk::Button::with_label("Escolher…");
    botao_escolher.set_valign(gtk::Align::Center);
    linha_alvo.add_suffix(&botao_escolher);
    grupo_alvo.add(&linha_alvo);

    let barra = gtk::ProgressBar::new();
    barra.set_visible(false);
    barra.set_show_text(true);
    let botao_cancelar = gtk::Button::with_label("Parar");
    botao_cancelar.set_visible(false);
    botao_cancelar.set_valign(gtk::Align::Center);
    let linha_progresso = adw::ActionRow::builder().title("Analisando…").build();
    linha_progresso.add_suffix(&barra);
    linha_progresso.add_suffix(&botao_cancelar);
    linha_progresso.set_visible(false);
    grupo_alvo.add(&linha_progresso);

    // Resultados
    let grupo_res = adw::PreferencesGroup::builder()
        .title("Maiores pastas e arquivos")
        .description("Do maior para o menor, até 4 níveis de profundidade")
        .build();
    let caixa_res = gtk::Box::new(gtk::Orientation::Vertical, 2);
    grupo_res.add(&caixa_res);

    let pagina = adw::PreferencesPage::new();
    pagina.add(&grupo_discos);
    pagina.add(&grupo_alvo);
    pagina.add(&grupo_res);

    let vista = adw::ToolbarView::new();
    vista.add_top_bar(&cabecalho);
    vista.set_content(Some(&pagina));
    janela.set_content(Some(&vista));

    // preenche os discos uma vez
    let discos = Disks::new_with_refreshed_list();
    for d in discos.list() {
        let total = d.total_space();
        let livre = d.available_space();
        let usado = total.saturating_sub(livre);
        let pct = if total > 0 {
            usado as f64 / total as f64 * 100.0
        } else {
            0.0
        };
        let rotulo = gtk::Label::new(Some(&format!(
            "{} — {} de {} ({:.0}%)",
            d.mount_point().display(),
            gib(usado),
            gib(total),
            pct
        )));
        rotulo.add_css_class("disk-line");
        rotulo.set_xalign(0.0);
        caixa_discos.append(&rotulo);
    }

    let cancelar = Arc::new(AtomicBool::new(false));

    // escolher pasta
    {
        let janela = janela.clone();
        let linha_alvo = linha_alvo.clone();
        let barra = barra.clone();
        let linha_progresso = linha_progresso.clone();
        let botao_cancelar = botao_cancelar.clone();
        let caixa_res = caixa_res.clone();
        let cancelar = cancelar.clone();

        botao_escolher.connect_clicked(move |_| {
            let seletor = gtk::FileDialog::builder()
                .title("Escolha a pasta")
                .modal(true)
                .build();
            let janela = janela.clone();
            let linha_alvo = linha_alvo.clone();
            let barra = barra.clone();
            let linha_progresso = linha_progresso.clone();
            let botao_cancelar = botao_cancelar.clone();
            let caixa_res = caixa_res.clone();
            let cancelar = cancelar.clone();

            seletor.select_folder(
                Some(&janela),
                gio::Cancellable::NONE,
                move |resultado| {
                    let pasta = match resultado {
                        Ok(f) => match f.path() {
                            Some(p) => p,
                            None => return,
                        },
                        Err(_) => return,
                    };
                    linha_alvo.set_title(&format!("{}", pasta.display()));
                    linha_alvo.set_subtitle("Analisando…");
                    barra.set_visible(true);
                    linha_progresso.set_visible(true);
                    botao_cancelar.set_visible(true);
                    barra.pulse();

                    while let Some(filho) = caixa_res.first_child() {
                        caixa_res.remove(&filho);
                    }
                    cancelar.store(false, Ordering::Relaxed);

                    // Widgets GTK NAO sao Send: nao podem ser capturados pela
                    // thread. A thread manda dados por canal; a main loop
                    // recebe, e so ela toca na UI. Tentar `MainContext::invoke`
                    // com widgets no closure nao compila (e339: `*mut c_void`
                    // cannot be sent between threads safely).
                    let cancelar = cancelar.clone();
                    let caixa_res = caixa_res.clone();
                    let barra = barra.clone();
                    let linha_progresso = linha_progresso.clone();
                    let botao_cancelar = botao_cancelar.clone();
                    let linha_alvo = linha_alvo.clone();
                    let (tx, rx) = async_channel::unbounded::<Mensagem>();
                    let lidos = Arc::new(AtomicU64::new(0));

                    thread::spawn(move || {
                        // A thread so manda DADOS. Nenhum widget atravessa.
                        let entradas = match fs::read_dir(&pasta) {
                            Ok(e) => e,
                            Err(erro) => {
                                let _ = tx.send_blocking(Mensagem::Erro(format!(
                                    "Não foi possível abrir: {erro}"
                                )));
                                return;
                            }
                        };
                        let mut achados: Vec<Achado> = Vec::new();
                        // Um conjunto de inodes para a varredura INTEIRA, e não
                        // um por entrada de primeiro nível: o mesmo hardlink
                        // pode aparecer em dois galhos diferentes.
                        let mut vistos: std::collections::HashSet<u64> =
                            std::collections::HashSet::new();
                        for entrada in entradas.flatten() {
                            if cancelar.load(Ordering::Relaxed) {
                                return;
                            }
                            let p = entrada.path();
                            let bytes = varrer(&p, PROFUNDIDADE, &cancelar, &mut vistos);
                            let n = lidos.fetch_add(1, Ordering::Relaxed) + 1;
                            let nome = entrada.file_name().to_string_lossy().to_string();
                            if tx
                                .send_blocking(Mensagem::Progresso(n, nome))
                                .is_err()
                            {
                                return; // a UI sumiu
                            }
                            achados.push(Achado { caminho: p, bytes });
                        }
                        achados.sort_by(|a, b| b.bytes.cmp(&a.bytes));
                        achados.truncate(TOP_N);
                        let _ = tx.send_blocking(Mensagem::Pronto(achados));
                    });

                    // Recepcao na main loop: aqui, e so aqui, os widgets sao tocados.
                    let caixa_res = caixa_res.clone();
                    let barra = barra.clone();
                    let linha_progresso = linha_progresso.clone();
                    let botao_cancelar = botao_cancelar.clone();
                    let linha_alvo = linha_alvo.clone();
                    glib::spawn_future_local(async move {
                        while let Ok(msg) = rx.recv().await {
                            match msg {
                                Mensagem::Progresso(n, nome) => {
                                    linha_alvo.set_subtitle(&format!(
                                        "{n} itens analisados — último: {nome}"
                                    ));
                                    barra.pulse();
                                }
                                Mensagem::Erro(texto) => {
                                    linha_alvo.set_subtitle(&texto);
                                    barra.set_visible(false);
                                    linha_progresso.set_visible(false);
                                    botao_cancelar.set_visible(false);
                                    break;
                                }
                                Mensagem::Pronto(achados) => {
                                    let maior = achados.iter().map(|a| a.bytes).max().unwrap_or(0);
                                    if achados.is_empty() {
                                        let vazio = gtk::Label::new(Some(
                                            "Nada encontrado — a pasta está vazia ou sem permissão de leitura.",
                                        ));
                                        vazio.set_xalign(0.0);
                                        caixa_res.append(&vazio);
                                    } else {
                                        for a in &achados {
                                            let linha = adw::ActionRow::builder()
                                                .title(
                                                    a.caminho
                                                        .file_name()
                                                        .map(|n| n.to_string_lossy().to_string())
                                                        .unwrap_or_else(|| {
                                                            a.caminho.display().to_string()
                                                        }),
                                                )
                                                .subtitle(a.caminho.display().to_string())
                                                .build();
                                            let tam = gtk::Label::new(Some(&gib(a.bytes)));
                                            tam.add_css_class("numeric");
                                            tam.set_valign(gtk::Align::Center);
                                            linha.add_suffix(&tam);
                                            caixa_res.append(&linha);
                                        }
                                        linha_alvo.set_subtitle(&format!(
                                            "{} itens, maior: {}",
                                            achados.len(),
                                            gib(maior)
                                        ));
                                    }
                                    barra.set_visible(false);
                                    linha_progresso.set_visible(false);
                                    botao_cancelar.set_visible(false);
                                    break;
                                }
                            }
                        }
                    });
                },
            );
        });
    }

    // cancelar
    {
        let cancelar = cancelar.clone();
        let barra = barra.clone();
        let linha_progresso = linha_progresso.clone();
        let botao_cancelar2 = botao_cancelar.clone();
        botao_cancelar.connect_clicked(move |_| {
            cancelar.store(true, Ordering::Relaxed);
            linha_progresso.set_visible(false);
            barra.set_visible(false);
            botao_cancelar2.set_visible(false);
        });
    }

    janela.present();
}
