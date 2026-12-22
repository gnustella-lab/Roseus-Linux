//! roseus-monitor — monitor de recursos da Roseus Linux.
//!
//! Substitui o `gnome-system-monitor` no metapacote `roseus-desktop`. Mostra
//! CPU (total, por núcleo e histórico), memória e swap, rede, discos e os
//! processos reais do sistema, com busca, ordenação, pausa e encerramento
//! confirmado.
//!
//! Decisões que valem explicar:
//!
//! - **A coleta roda fora da thread GTK.** `sysinfo` percorre `/proc` e monta
//!   centenas de processos por amostra; fazer isso na main loop faria a janela
//!   engasgar a cada segundo. A thread só manda `Evento` por canal `mpsc`; quem
//!   toca em widget é a main loop, que drena o canal num timeout curto.
//! - **Pausa de verdade.** O botão manda `Comando::Pausar` para a thread:
//!   enquanto pausado não há leitura nem histórico novo, então o app fica em
//!   repouso em vez de só esconder os números.
//! - **Encerrar é assíncrono e protegido.** O pedido vai para a mesma thread
//!   (que tem o `System` vivo) e a resposta volta como evento. Antes de mandar
//!   SIGTERM, o início do processo é comparado com o que a linha mostrava:
//!   PID reaproveitado não é encerrado (`collect::verifica_alvo`).
//! - **Os gráficos são um `DrawingArea` com Cairo.** Não há dependência extra:
//!   `collect::pontos` transforma o histórico circular em coordenadas e o
//!   desenho só usa o `cairo` re-exportado pelo gtk4.
//! - **Falha de coleta aparece na tela.** Um banner com "Tentar de novo"
//!   reinicia a thread; o app nunca fica mostrando números velhos como se
//!   fossem atuais.
//!
//! A lógica sem GTK (histórico, ordenação, busca, proteção do PID e
//! formatação) vive em `collect.rs` e tem testes que rodam sem display.

mod collect;
mod theme;

use std::cell::{Cell, RefCell};
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use adw::prelude::*;
// `glib` vem do gtk4 (re-exportado); declarar a crate direto no Cargo.toml
// arriscaria fixar uma versão diferente da que o gtk4 usa.
use gtk::glib;

use collect::{
    chave_lista, encerrar, filtrar, formata_bytes, formata_pct, formata_pct_compacto,
    formata_taxa, limite_lista, ordenar, percentual, Alvo, Coletor, Comando, Evento,
    Historico, Ordem, Snapshot, HISTORICO_LEN,
};

/// Intervalo entre amostras.
const INTERVALO: Duration = Duration::from_secs(1);
/// Frequência com que a main loop drena o canal da thread de coleta. Curto o
/// bastante para a UI reagir na hora, longo o bastante para não gastar CPU.
const POLL: Duration = Duration::from_millis(150);

const LARGURA_MIN: i32 = 860;
const ALTURA_MIN: i32 = 500;

/// Tokens da paleta, em componentes de 0..1 para o Cairo.
const COR_CPU: (f64, f64, f64) = (0.914, 0.471, 0.627);
const COR_RAM: (f64, f64, f64) = (0.957, 0.663, 0.776);

fn main() -> glib::ExitCode {
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--version" | "-v" => {
                println!("roseus-monitor {}", env!("CARGO_PKG_VERSION"));
                return glib::ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                println!("Uso: roseus-monitor

Abre o Monitor do Sistema da Roseus Linux.");
                return glib::ExitCode::SUCCESS;
            }
            _ => {}
        }
    }

    let app = adw::Application::builder()
        .application_id("org.roseus.Monitor")
        .build();

    app.connect_activate(construir_ui);
    app.run()
}

// --- estado -----------------------------------------------------------

/// Um núcleo desenhado no cartão de núcleos.
struct Nucleo {
    valor: gtk::Label,
    barra: gtk::ProgressBar,
}

/// Canais e estado da thread de coleta. Fica num `RefCell` porque a UI troca
/// os canais quando reinicia a monitoração.
struct Sessao {
    comandos: Option<Sender<Comando>>,
    eventos: Option<Receiver<Evento>>,
    pausado: bool,
    vivo: bool,
}

impl Sessao {
    fn nova() -> Self {
        Self {
            comandos: None,
            eventos: None,
            pausado: false,
            vivo: false,
        }
    }

    /// Sobe a thread e devolve erro se o `spawn` falhar. A thread é solta: ela
    /// termina sozinha quando o canal cai (janela fechada) ou quando a coleta
    /// falha e o `Sender` é descartado.
    fn iniciar(&mut self, pausado: bool) -> Result<(), String> {
        self.comandos = None;
        self.eventos = None;
        self.vivo = false;
        self.pausado = pausado;

        let (comandos, recebidos) = mpsc::channel::<Comando>();
        let (eventos, recebidos_eventos) = mpsc::channel::<Evento>();
        // Uma cópia do Sender fica fora do corpo para avisar caso a thread
        // entre em pânico (o corpo move o original).
        let panico = eventos.clone();

        thread::Builder::new()
            .name("coleta-monitor".to_string())
            .spawn(move || {
                let resultado = std::panic::catch_unwind(AssertUnwindSafe(move || {
                    trabalho(recebidos, eventos, pausado);
                }));
                if resultado.is_err() {
                    let _ = panico.send(Evento::Amostra(Err(
                        "A coleta de dados parou inesperadamente.".to_string(),
                    )));
                }
            })
            .map_err(|erro| format!("Não foi possível iniciar a coleta: {erro}"))?;

        self.comandos = Some(comandos);
        self.eventos = Some(recebidos_eventos);
        self.vivo = true;
        Ok(())
    }

    fn enviar(&self, comando: Comando) -> bool {
        match &self.comandos {
            Some(canal) => canal.send(comando).is_ok(),
            None => false,
        }
    }
}

struct App {
    janela: adw::ApplicationWindow,
    toast: adw::ToastOverlay,
    banner: adw::Banner,
    selo: gtk::Label,
    pausar: gtk::ToggleButton,
    icone_pausa: gtk::Image,
    rotulo_pausa: gtk::Label,
    valor_cpu: gtk::Label,
    detalhe_cpu: gtk::Label,
    grafico_cpu: gtk::DrawingArea,
    valor_ram: gtk::Label,
    barra_ram: gtk::ProgressBar,
    detalhe_ram: gtk::Label,
    detalhe_swap: gtk::Label,
    barra_swap: gtk::ProgressBar,
    grafico_ram: gtk::DrawingArea,
    historico: Rc<RefCell<Historico>>,
    grade_nucleos: gtk::Grid,
    nucleos: RefCell<Vec<Nucleo>>,
    valor_rx: gtk::Label,
    valor_tx: gtk::Label,
    detalhe_rede: gtk::Label,
    caixa_discos: gtk::Box,
    busca: gtk::SearchEntry,
    ordem: gtk::DropDown,
    icone_ordem: gtk::Image,
    direcao: gtk::Button,
    lista_procs: gtk::ListBox,
    rolagem_procs: gtk::ScrolledWindow,
    vazio: gtk::Label,
    contagem: gtk::Label,
    filtro: RefCell<String>,
    ordem_atual: Cell<Ordem>,
    decrescente: Cell<bool>,
    chave: Cell<u64>,
    ultimo: RefCell<Option<Rc<Snapshot>>>,
    sessao: RefCell<Sessao>,
}

impl App {
    fn mostrar_erro(&self, mensagem: &str) {
        self.banner.set_title(mensagem);
        self.banner.set_revealed(true);
        self.atualizar_selo();
        let aviso = adw::Toast::new(mensagem);
        aviso.set_timeout(5);
        self.toast.add_toast(aviso);
    }

    fn aviso(&self, mensagem: &str) {
        let aviso = adw::Toast::new(mensagem);
        aviso.set_timeout(4);
        self.toast.add_toast(aviso);
    }

    fn atualizar_selo(&self) {
        let (vivo, pausado) = {
            let sessao = self.sessao.borrow();
            (sessao.vivo, sessao.pausado)
        };
        self.selo.remove_css_class("chip-paused");
        self.selo.remove_css_class("chip-erro");
        if !vivo {
            self.selo.set_text("● Parado");
            self.selo.add_css_class("chip-erro");
        } else if pausado {
            self.selo.set_text("● Pausado");
            self.selo.add_css_class("chip-paused");
        } else {
            self.selo.set_text("● Ao vivo");
        }
    }

    fn atualizar_icone_ordem(&self) {
        let decrescente = self.decrescente.get();
        let (icone, dica) = if decrescente {
            (
                "view-sort-descending-symbolic",
                "Ordem decrescente — clique para inverter",
            )
        } else {
            (
                "view-sort-ascending-symbolic",
                "Ordem crescente — clique para inverter",
            )
        };
        self.icone_ordem.set_icon_name(Some(icone));
        self.direcao.set_tooltip_text(Some(dica));
    }

    fn atualizar_nucleos(&self, snap: &Snapshot) {
        let quantidade = snap.cpus.len();
        let mut nucleos = self.nucleos.borrow_mut();
        if nucleos.len() != quantidade {
            while let Some(filho) = self.grade_nucleos.first_child() {
                self.grade_nucleos.remove(&filho);
            }
            nucleos.clear();
            for indice in 0..quantidade {
                let celula = gtk::Box::new(gtk::Orientation::Vertical, 3);
                let topo = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                let nome = gtk::Label::new(Some(&format!("Núcleo {}", indice + 1)));
                nome.add_css_class("core-label");
                nome.set_xalign(0.0);
                nome.set_hexpand(true);
                nome.set_ellipsize(gtk::pango::EllipsizeMode::End);
                let valor = gtk::Label::new(Some("—"));
                valor.add_css_class("core-value");
                valor.set_xalign(1.0);
                topo.append(&nome);
                topo.append(&valor);
                let barra = gtk::ProgressBar::new();
                barra.set_fraction(0.0);
                celula.append(&topo);
                celula.append(&barra);
                self.grade_nucleos.attach(
                    &celula,
                    (indice % 2) as i32,
                    (indice / 2) as i32,
                    1,
                    1,
                );
                nucleos.push(Nucleo { valor, barra });
            }
        }
        for (indice, nucleo) in nucleos.iter().enumerate() {
            let uso = snap.cpus.get(indice).copied().unwrap_or(0.0) as f64;
            nucleo.barra.set_fraction((uso / 100.0).clamp(0.0, 1.0));
            nucleo.valor.set_text(&formata_pct_compacto(uso));
            tonalidade(&nucleo.barra, uso);
        }
    }

    fn atualizar_discos(&self, snap: &Snapshot) {
        limpar(&self.caixa_discos);
        if snap.discos.is_empty() {
            let vazio = gtk::Label::new(Some("Nenhum sistema de arquivos montado para mostrar."));
            vazio.add_css_class("metric-caption");
            vazio.set_xalign(0.0);
            self.caixa_discos.append(&vazio);
            return;
        }
        for disco in &snap.discos {
            let uso = percentual(disco.usado, disco.total);
            let linha = gtk::Box::new(gtk::Orientation::Vertical, 5);

            let topo = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let nome = gtk::Label::new(Some(&rotulo_montagem(&disco.local)));
            nome.add_css_class("section-label");
            nome.set_xalign(0.0);
            nome.set_hexpand(true);
            nome.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let valor = gtk::Label::new(Some(&formata_pct_compacto(uso)));
            valor.add_css_class("core-value");
            valor.set_xalign(1.0);
            topo.append(&nome);
            topo.append(&valor);

            let barra = gtk::ProgressBar::new();
            barra.set_fraction((uso / 100.0).clamp(0.0, 1.0));
            tonalidade(&barra, uso);

            let detalhe = gtk::Label::new(Some(&format!(
                "{} de {} · {} livres",
                formata_bytes(disco.usado),
                formata_bytes(disco.total),
                formata_bytes(disco.total.saturating_sub(disco.usado))
            )));
            detalhe.add_css_class("metric-caption");
            detalhe.set_xalign(0.0);
            detalhe.set_ellipsize(gtk::pango::EllipsizeMode::End);

            linha.append(&topo);
            linha.append(&barra);
            linha.append(&detalhe);
            linha.set_tooltip_text(Some(&format!(
                "{} em {}",
                disco.sistema, disco.dispositivo
            )));
            self.caixa_discos.append(&linha);
        }
    }

    fn aplicar(app: &Rc<App>, snap: Rc<Snapshot>) {
        let uso_ram = percentual(snap.mem_usada, snap.mem_total);
        {
            let mut historico = app.historico.borrow_mut();
            historico.registrar(snap.cpu_global, uso_ram as f32);
        }
        *app.ultimo.borrow_mut() = Some(snap.clone());

        // Processador
        app.valor_cpu
            .set_text(&formata_pct_compacto(snap.cpu_global as f64));
        let media = app.historico.borrow().medias().0;
        let nucleos = if snap.nucleos == 1 {
            "1 núcleo".to_string()
        } else {
            format!("{} núcleos", snap.nucleos)
        };
        let carga = format!("{:.2}", snap.carga).replace('.', ",");
        app.detalhe_cpu.set_text(&format!(
            "{nucleos} · carga {carga} · média {}",
            formata_pct(media as f64)
        ));

        // Memória
        app.valor_ram.set_text(&formata_pct_compacto(uso_ram));
        app.barra_ram.set_fraction((uso_ram / 100.0).clamp(0.0, 1.0));
        tonalidade(&app.barra_ram, uso_ram);
        let livre = snap.mem_total.saturating_sub(snap.mem_usada);
        app.detalhe_ram.set_text(&format!(
            "{} de {} · {} livres",
            formata_bytes(snap.mem_usada),
            formata_bytes(snap.mem_total),
            formata_bytes(livre)
        ));

        // Swap: só ocupa espaço quando existe.
        if snap.swap_total > 0 {
            let uso = percentual(snap.swap_usada, snap.swap_total);
            app.barra_swap.set_visible(true);
            app.detalhe_swap.set_visible(true);
            app.barra_swap.set_fraction((uso / 100.0).clamp(0.0, 1.0));
            tonalidade(&app.barra_swap, uso);
            app.detalhe_swap.set_text(&format!(
                "Swap: {} de {}",
                formata_bytes(snap.swap_usada),
                formata_bytes(snap.swap_total)
            ));
        } else {
            app.barra_swap.set_visible(false);
            app.detalhe_swap.set_visible(false);
        }

        // Rede
        app.valor_rx.set_text(&format!("↓ {}", formata_taxa(snap.rx_s)));
        app.valor_tx.set_text(&format!("↑ {}", formata_taxa(snap.tx_s)));
        app.detalhe_rede.set_text(&match snap.interfaces {
            0 => "sem interface ativa".to_string(),
            1 => "1 interface ativa".to_string(),
            total => format!("{total} interfaces ativas"),
        });

        app.atualizar_nucleos(&snap);
        app.atualizar_discos(&snap);
        App::atualizar_processos(app, &snap);

        app.grafico_cpu.queue_draw();
        app.grafico_ram.queue_draw();
    }

    fn atualizar_processos(app: &Rc<App>, snap: &Snapshot) {
        let filtro = app.filtro.borrow().clone();
        let mut refs: Vec<&collect::ProcessoInfo> = snap.processos.iter().collect();
        ordenar(&mut refs, app.ordem_atual.get(), app.decrescente.get());
        let filtrados = filtrar(&refs, &filtro);
        let total = snap.processos.len();
        let limite = limite_lista(!filtro.trim().is_empty());
        let visiveis: Vec<&collect::ProcessoInfo> = filtrados.into_iter().take(limite).collect();

        let texto_contagem = if visiveis.len() == total {
            if total == 1 {
                "1 processo".to_string()
            } else {
                format!("{total} processos")
            }
        } else {
            format!("{} de {} processos", visiveis.len(), total)
        };
        app.contagem.set_text(&texto_contagem);

        if visiveis.is_empty() {
            limpar_lista(&app.lista_procs);
            app.chave.set(0);
            app.lista_procs.set_visible(false);
            app.vazio.set_visible(true);
            if filtro.trim().is_empty() {
                app.vazio
                    .set_text("Nenhum processo visível neste momento.");
            } else {
                app.vazio
                    .set_text(&format!("Nenhum processo corresponde a “{}”.", filtro.trim()));
            }
            return;
        }

        let chave = chave_lista(&visiveis);
        if chave == app.chave.get() {
            return;
        }
        app.chave.set(chave);

        let ajuste = app.rolagem_procs.vadjustment();
        let posicao = ajuste.value();
        limpar_lista(&app.lista_procs);
        for processo in &visiveis {
            app.lista_procs
                .append(&linha_processo(app, processo, snap.mem_total));
        }
        app.vazio.set_visible(false);
        app.lista_procs.set_visible(true);
        let limite_rolagem = (ajuste.upper() - ajuste.page_size()).max(0.0);
        ajuste.set_value(posicao.min(limite_rolagem));
    }

    fn forcar_lista(app: &Rc<App>) {
        app.chave.set(0);
        let ultimo = app.ultimo.borrow().clone();
        if let Some(snapshot) = ultimo {
            App::atualizar_processos(app, &snapshot);
        }
    }

    fn iniciar_sessao(app: &Rc<App>) {
        let pausado = app.pausar.is_active();
        let resultado = {
            let mut sessao = app.sessao.borrow_mut();
            sessao.iniciar(pausado)
        };
        match resultado {
            Ok(()) => {
                app.banner.set_revealed(false);
                app.atualizar_selo();
                app.chave.set(0);
                app.historico.borrow_mut().limpar();
                app.grafico_cpu.queue_draw();
                app.grafico_ram.queue_draw();
            }
            Err(mensagem) => {
                app.banner.set_title(&mensagem);
                app.banner.set_revealed(true);
                app.atualizar_selo();
            }
        }
    }

    fn processar_eventos(app: &Rc<App>) {
        let mut eventos = Vec::new();
        let mut desconectado = false;
        {
            let sessao = app.sessao.borrow();
            if let Some(receptor) = sessao.eventos.as_ref() {
                loop {
                    match receptor.try_recv() {
                        Ok(evento) => eventos.push(evento),
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            desconectado = true;
                            break;
                        }
                    }
                }
            }
        }

        let mut erro: Option<String> = None;
        for evento in eventos {
            match evento {
                Evento::Amostra(Ok(snapshot)) => App::aplicar(app, Rc::new(snapshot)),
                Evento::Amostra(Err(mensagem)) => erro = Some(mensagem),
                Evento::Encerrado { alvo, resultado } => {
                    app.aviso(&resultado.frase(&alvo));
                }
            }
        }

        if desconectado || erro.is_some() {
            {
                let mut sessao = app.sessao.borrow_mut();
                sessao.eventos = None;
                sessao.comandos = None;
                sessao.vivo = false;
            }
            app.mostrar_erro(erro.as_deref().unwrap_or(
                "A coleta de dados parou. Use “Tentar de novo” para reiniciar.",
            ));
        }
    }
}

// --- thread de coleta --------------------------------------------------

/// Loop da thread: espera um comando por até um segundo; quando o tempo
/// esgota, tira uma amostra. `recv_timeout` deixa o encerramento e a pausa
/// serem atendidos na hora, sem polling.
fn trabalho(comandos: Receiver<Comando>, eventos: Sender<Evento>, pausado_inicial: bool) {
    let mut coletor = Coletor::new();
    let mut pausado = pausado_inicial;

    // Primeira leitura imediata: a janela abre com números, não com "—".
    if !enviar_amostra(&mut coletor, &eventos) {
        return;
    }

    loop {
        match comandos.recv_timeout(INTERVALO) {
            Ok(Comando::Pausar(novo)) => {
                pausado = novo;
                if !pausado && !enviar_amostra(&mut coletor, &eventos) {
                    return;
                }
            }
            Ok(Comando::Encerrar(alvo)) => {
                let resultado = encerrar(&alvo);
                if eventos
                    .send(Evento::Encerrado { alvo, resultado })
                    .is_err()
                {
                    return;
                }
                // Atualiza a lista logo depois do sinal, para a linha sumir
                // sem esperar o próximo tick.
                if !pausado && !enviar_amostra(&mut coletor, &eventos) {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if !pausado && !enviar_amostra(&mut coletor, &eventos) {
                    return;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Devolve `false` quando a amostra falhou (a thread deve parar) ou quando a
/// UI sumiu.
fn enviar_amostra(coletor: &mut Coletor, eventos: &Sender<Evento>) -> bool {
    let resultado = coletor.sample();
    let fatal = resultado.is_err();
    if eventos.send(Evento::Amostra(resultado)).is_err() {
        return false;
    }
    !fatal
}

// --- interface ---------------------------------------------------------

fn construir_ui(app: &adw::Application) {
    theme::install();

    let janela = adw::ApplicationWindow::builder()
        .application(app)
        .title("Monitor do Sistema")
        .default_width(1000)
        .default_height(560)
        .build();
    janela.set_size_request(LARGURA_MIN, ALTURA_MIN);

    // --- barra de título -------------------------------------------------
    let cabecalho = adw::HeaderBar::new();
    let marca = gtk::Label::new(None);
    // Wordmark da marca: só o "r" é rosa e não existe ponto depois dele.
    marca.set_markup("<span foreground=\"#e978a0\" font_weight=\"800\">r</span>oseus");
    marca.add_css_class("wordmark");
    marca.set_valign(gtk::Align::Center);
    marca.set_tooltip_text(Some(&format!("Roseus Linux {}", env!("CARGO_PKG_VERSION"))));
    cabecalho.pack_start(&marca);
    let titulo = adw::WindowTitle::new(
        "Monitor do Sistema",
        &format!("Roseus Linux {}", env!("CARGO_PKG_VERSION")),
    );
    cabecalho.set_title_widget(Some(&titulo));

    let selo = gtk::Label::new(Some("● Ao vivo"));
    selo.add_css_class("chip");
    selo.set_valign(gtk::Align::Center);
    selo.set_tooltip_text(Some("Estado da atualização automática"));

    let icone_pausa = gtk::Image::from_icon_name("media-playback-pause-symbolic");
    let rotulo_pausa = gtk::Label::new(Some("Pausar"));
    let caixa_pausa = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    caixa_pausa.append(&icone_pausa);
    caixa_pausa.append(&rotulo_pausa);
    let pausar = gtk::ToggleButton::new();
    pausar.add_css_class("flat");
    pausar.add_css_class("pause-toggle");
    pausar.set_child(Some(&caixa_pausa));
    pausar.set_valign(gtk::Align::Center);
    pausar.set_tooltip_text(Some("Pausar a atualização automática"));
    let acoes = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    acoes.append(&selo);
    acoes.append(&pausar);
    cabecalho.pack_end(&acoes);

    let banner = adw::Banner::new("Não foi possível ler os dados do sistema.");
    banner.set_button_label(Some("Tentar de novo"));
    banner.set_revealed(false);

    // --- coluna esquerda: recursos --------------------------------------
    let coluna_esq = gtk::Box::new(gtk::Orientation::Vertical, 14);
    coluna_esq.set_margin_top(16);
    coluna_esq.set_margin_bottom(16);
    coluna_esq.set_margin_start(16);
    coluna_esq.set_margin_end(16);

    let historico = Rc::new(RefCell::new(Historico::nova(HISTORICO_LEN)));

    // Cartão de desempenho: CPU e memória com histórico.
    let cartao_metricas = cartao();

    let linha_cpu = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let rotulo_cpu = gtk::Label::new(Some("Processador"));
    rotulo_cpu.add_css_class("section-label");
    rotulo_cpu.set_xalign(0.0);
    rotulo_cpu.set_hexpand(true);
    let valor_cpu = gtk::Label::new(Some("—"));
    valor_cpu.add_css_class("metric-value");
    valor_cpu.set_xalign(1.0);
    linha_cpu.append(&rotulo_cpu);
    linha_cpu.append(&valor_cpu);

    let detalhe_cpu = gtk::Label::new(Some("Aguardando a primeira leitura…"));
    detalhe_cpu.add_css_class("metric-caption");
    detalhe_cpu.set_xalign(0.0);
    detalhe_cpu.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let grafico_cpu = gtk::DrawingArea::new();
    grafico_cpu.set_content_height(48);
    grafico_cpu.set_hexpand(true);
    grafico_cpu.set_tooltip_text(Some("Uso de CPU nos últimos 2 minutos"));

    let linha_ram = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let rotulo_ram = gtk::Label::new(Some("Memória"));
    rotulo_ram.add_css_class("section-label");
    rotulo_ram.set_xalign(0.0);
    rotulo_ram.set_hexpand(true);
    let valor_ram = gtk::Label::new(Some("—"));
    valor_ram.add_css_class("metric-value");
    valor_ram.set_xalign(1.0);
    linha_ram.append(&rotulo_ram);
    linha_ram.append(&valor_ram);

    let barra_ram = gtk::ProgressBar::new();
    barra_ram.set_fraction(0.0);
    let detalhe_ram = gtk::Label::new(Some(" "));
    detalhe_ram.add_css_class("metric-caption");
    detalhe_ram.set_xalign(0.0);
    detalhe_ram.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let grafico_ram = gtk::DrawingArea::new();
    grafico_ram.set_content_height(42);
    grafico_ram.set_hexpand(true);
    grafico_ram.set_tooltip_text(Some("Uso de memória nos últimos 2 minutos"));

    let detalhe_swap = gtk::Label::new(Some(" "));
    detalhe_swap.add_css_class("metric-caption");
    detalhe_swap.set_xalign(0.0);
    detalhe_swap.set_visible(false);
    let barra_swap = gtk::ProgressBar::new();
    barra_swap.set_fraction(0.0);
    barra_swap.set_visible(false);

    cartao_metricas.append(&linha_cpu);
    cartao_metricas.append(&detalhe_cpu);
    cartao_metricas.append(&grafico_cpu);
    cartao_metricas.append(&divisor_horizontal());
    cartao_metricas.append(&linha_ram);
    cartao_metricas.append(&barra_ram);
    cartao_metricas.append(&detalhe_ram);
    cartao_metricas.append(&grafico_ram);
    cartao_metricas.append(&detalhe_swap);
    cartao_metricas.append(&barra_swap);

    // Cartão de núcleos.
    let cartao_nucleos = cartao();
    let topo_nucleos = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let titulo_nucleos = gtk::Label::new(Some("Núcleos"));
    titulo_nucleos.add_css_class("section-label");
    titulo_nucleos.set_xalign(0.0);
    titulo_nucleos.set_hexpand(true);
    let dica_nucleos = gtk::Label::new(Some("carga por núcleo"));
    dica_nucleos.add_css_class("metric-caption");
    dica_nucleos.set_xalign(1.0);
    topo_nucleos.append(&titulo_nucleos);
    topo_nucleos.append(&dica_nucleos);

    let grade_nucleos = gtk::Grid::new();
    grade_nucleos.set_column_spacing(14);
    grade_nucleos.set_row_spacing(7);
    grade_nucleos.set_column_homogeneous(true);
    grade_nucleos.set_hexpand(true);

    cartao_nucleos.append(&topo_nucleos);
    cartao_nucleos.append(&grade_nucleos);

    // Cartão de rede.
    let cartao_rede = cartao();
    let topo_rede = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let titulo_rede = gtk::Label::new(Some("Rede"));
    titulo_rede.add_css_class("section-label");
    titulo_rede.set_xalign(0.0);
    titulo_rede.set_hexpand(true);
    let detalhe_rede = gtk::Label::new(Some("—"));
    detalhe_rede.add_css_class("metric-caption");
    detalhe_rede.set_xalign(1.0);
    topo_rede.append(&titulo_rede);
    topo_rede.append(&detalhe_rede);

    let taxas = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let coluna_rx = gtk::Box::new(gtk::Orientation::Vertical, 2);
    coluna_rx.set_hexpand(true);
    let rotulo_rx = gtk::Label::new(Some("Recebido"));
    rotulo_rx.add_css_class("metric-caption");
    rotulo_rx.set_xalign(0.0);
    let valor_rx = gtk::Label::new(Some("↓ —"));
    valor_rx.add_css_class("metric-value-small");
    valor_rx.set_xalign(0.0);
    coluna_rx.append(&rotulo_rx);
    coluna_rx.append(&valor_rx);

    let coluna_tx = gtk::Box::new(gtk::Orientation::Vertical, 2);
    coluna_tx.set_hexpand(true);
    let rotulo_tx = gtk::Label::new(Some("Enviado"));
    rotulo_tx.add_css_class("metric-caption");
    rotulo_tx.set_xalign(0.0);
    let valor_tx = gtk::Label::new(Some("↑ —"));
    valor_tx.add_css_class("metric-value-small");
    valor_tx.set_xalign(0.0);
    coluna_tx.append(&rotulo_tx);
    coluna_tx.append(&valor_tx);

    taxas.append(&coluna_rx);
    taxas.append(&coluna_tx);
    cartao_rede.append(&topo_rede);
    cartao_rede.append(&taxas);

    // Cartão de armazenamento.
    let cartao_discos = cartao();
    let topo_discos = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let titulo_discos = gtk::Label::new(Some("Armazenamento"));
    titulo_discos.add_css_class("section-label");
    titulo_discos.set_xalign(0.0);
    titulo_discos.set_hexpand(true);
    let dica_discos = gtk::Label::new(Some("por ponto de montagem"));
    dica_discos.add_css_class("metric-caption");
    dica_discos.set_xalign(1.0);
    topo_discos.append(&titulo_discos);
    topo_discos.append(&dica_discos);
    let caixa_discos = gtk::Box::new(gtk::Orientation::Vertical, 12);
    cartao_discos.append(&topo_discos);
    cartao_discos.append(&caixa_discos);

    coluna_esq.append(&cartao_metricas);
    coluna_esq.append(&cartao_nucleos);
    coluna_esq.append(&cartao_rede);
    coluna_esq.append(&cartao_discos);

    let rolagem_esq = gtk::ScrolledWindow::new();
    rolagem_esq.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem_esq.set_child(Some(&coluna_esq));
    rolagem_esq.set_min_content_width(370);
    rolagem_esq.set_max_content_width(400);
    rolagem_esq.set_vexpand(true);

    // --- coluna direita: processos --------------------------------------
    let coluna_dir = gtk::Box::new(gtk::Orientation::Vertical, 10);
    coluna_dir.set_margin_top(16);
    coluna_dir.set_margin_bottom(16);
    coluna_dir.set_margin_start(16);
    coluna_dir.set_margin_end(16);
    coluna_dir.set_hexpand(true);
    coluna_dir.set_vexpand(true);

    let linha_titulo = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let titulo_procs = gtk::Label::new(Some("Processos"));
    titulo_procs.add_css_class("titulo-lista");
    titulo_procs.set_xalign(0.0);
    titulo_procs.set_hexpand(true);
    let contagem = gtk::Label::new(Some("—"));
    contagem.add_css_class("chip");
    contagem.set_valign(gtk::Align::Center);
    contagem.set_tooltip_text(Some("Processos listados / processos do sistema"));
    linha_titulo.append(&titulo_procs);
    linha_titulo.append(&contagem);

    let busca = gtk::SearchEntry::new();
    busca.set_placeholder_text(Some("Buscar por nome ou PID"));
    busca.set_hexpand(true);
    busca.set_tooltip_text(Some("Filtra a lista enquanto você digita"));

    let ordem = gtk::DropDown::from_strings(&["CPU", "Memória", "Nome", "PID"]);
    ordem.set_selected(0);
    ordem.set_tooltip_text(Some("Ordenar a lista por"));

    let icone_ordem = gtk::Image::from_icon_name("view-sort-descending-symbolic");
    let direcao = gtk::Button::new();
    direcao.set_child(Some(&icone_ordem));
    direcao.add_css_class("flat");
    direcao.set_tooltip_text(Some("Ordem decrescente — clique para inverter"));

    let controles = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    controles.append(&busca);
    controles.append(&ordem);
    controles.append(&direcao);

    let lista_procs = gtk::ListBox::new();
    lista_procs.add_css_class("procs");
    lista_procs.set_selection_mode(gtk::SelectionMode::None);
    lista_procs.set_visible(false);

    let vazio = gtk::Label::new(Some("Aguardando a primeira leitura…"));
    vazio.add_css_class("vazio");
    vazio.set_xalign(0.0);
    vazio.set_margin_top(28);
    vazio.set_margin_start(6);

    let conteudo_lista = gtk::Box::new(gtk::Orientation::Vertical, 0);
    conteudo_lista.append(&lista_procs);
    conteudo_lista.append(&vazio);

    let rolagem_procs = gtk::ScrolledWindow::new();
    rolagem_procs.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem_procs.set_child(Some(&conteudo_lista));
    rolagem_procs.set_vexpand(true);

    coluna_dir.append(&linha_titulo);
    coluna_dir.append(&controles);
    coluna_dir.append(&rolagem_procs);

    // --- gráficos --------------------------------------------------------
    {
        let historico = historico.clone();
        grafico_cpu.set_draw_func(move |_area, contexto, largura, altura| {
            let serie = historico.borrow().cpu();
            desenhar_grafico(contexto, largura, altura, &serie, COR_CPU);
        });
    }
    {
        let historico = historico.clone();
        grafico_ram.set_draw_func(move |_area, contexto, largura, altura| {
            let serie = historico.borrow().ram();
            desenhar_grafico(contexto, largura, altura, &serie, COR_RAM);
        });
    }

    // --- montagem --------------------------------------------------------
    let divisor = gtk::Separator::new(gtk::Orientation::Vertical);
    divisor.add_css_class("divisor-v");

    let conteudo = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    conteudo.append(&rolagem_esq);
    conteudo.append(&divisor);
    conteudo.append(&coluna_dir);

    let vista = adw::ToolbarView::new();
    vista.add_top_bar(&cabecalho);
    vista.add_top_bar(&banner);
    vista.set_content(Some(&conteudo));

    let toast = adw::ToastOverlay::new();
    toast.set_child(Some(&vista));
    janela.set_content(Some(&toast));

    let estado = Rc::new(App {
        janela,
        toast,
        banner,
        selo,
        pausar,
        icone_pausa,
        rotulo_pausa,
        valor_cpu,
        detalhe_cpu,
        grafico_cpu,
        valor_ram,
        barra_ram,
        detalhe_ram,
        detalhe_swap,
        barra_swap,
        grafico_ram,
        historico,
        grade_nucleos,
        nucleos: RefCell::new(Vec::new()),
        valor_rx,
        valor_tx,
        detalhe_rede,
        caixa_discos,
        busca,
        ordem,
        icone_ordem,
        direcao,
        lista_procs,
        rolagem_procs,
        vazio,
        contagem,
        filtro: RefCell::new(String::new()),
        ordem_atual: Cell::new(Ordem::Cpu),
        decrescente: Cell::new(true),
        chave: Cell::new(0),
        ultimo: RefCell::new(None),
        sessao: RefCell::new(Sessao::nova()),
    });

    // --- sinais ----------------------------------------------------------
    {
        let estado = estado.clone();
        let busca = estado.busca.clone();
        busca.connect_search_changed(move |entrada| {
            *estado.filtro.borrow_mut() = entrada.text().to_string();
            App::forcar_lista(&estado);
        });
    }
    {
        let estado = estado.clone();
        let ordem = estado.ordem.clone();
        ordem.connect_selected_notify(move |seletor| {
            let ordem = Ordem::TODAS
                .get(seletor.selected() as usize)
                .copied()
                .unwrap_or(Ordem::Cpu);
            estado.ordem_atual.set(ordem);
            estado.decrescente.set(ordem.padrao_decrescente());
            estado.atualizar_icone_ordem();
            App::forcar_lista(&estado);
        });
    }
    {
        let estado = estado.clone();
        let direcao = estado.direcao.clone();
        direcao.connect_clicked(move |_| {
            estado.decrescente.set(!estado.decrescente.get());
            estado.atualizar_icone_ordem();
            App::forcar_lista(&estado);
        });
    }
    {
        let estado = estado.clone();
        let pausar = estado.pausar.clone();
        pausar.connect_toggled(move |botao| {
            let ativo = botao.is_active();
            let (icone, texto, dica) = if ativo {
                (
                    "media-playback-start-symbolic",
                    "Retomar",
                    "Retomar a atualização automática",
                )
            } else {
                (
                    "media-playback-pause-symbolic",
                    "Pausar",
                    "Pausar a atualização automática",
                )
            };
            estado.icone_pausa.set_icon_name(Some(icone));
            estado.rotulo_pausa.set_text(texto);
            botao.set_tooltip_text(Some(dica));
            {
                let mut sessao = estado.sessao.borrow_mut();
                sessao.pausado = ativo;
                let _ = sessao.enviar(Comando::Pausar(ativo));
            }
            estado.atualizar_selo();
            if ativo {
                estado.aviso("Atualização pausada.");
            }
        });
    }
    {
        let estado = estado.clone();
        let banner = estado.banner.clone();
        banner.connect_button_clicked(move |_| {
            App::iniciar_sessao(&estado);
        });
    }

    // Drenagem do canal na main loop: aqui, e só aqui, widgets são tocados.
    {
        let estado = estado.clone();
        glib::timeout_add_local(POLL, move || {
            App::processar_eventos(&estado);
            glib::ControlFlow::Continue
        });
    }

    App::iniciar_sessao(&estado);
    estado.janela.present();
}

// --- widgets auxiliares ------------------------------------------------

fn cartao() -> gtk::Box {
    let cartao = gtk::Box::new(gtk::Orientation::Vertical, 8);
    cartao.add_css_class("card");
    cartao
}

fn divisor_horizontal() -> gtk::Separator {
    let divisor = gtk::Separator::new(gtk::Orientation::Horizontal);
    divisor.add_css_class("divisor-h");
    divisor.set_margin_top(4);
    divisor.set_margin_bottom(4);
    divisor
}

fn limpar(caixa: &gtk::Box) {
    while let Some(filho) = caixa.first_child() {
        caixa.remove(&filho);
    }
}

fn limpar_lista(lista: &gtk::ListBox) {
    while let Some(filho) = lista.first_child() {
        lista.remove(&filho);
    }
}

fn tonalidade(barra: &gtk::ProgressBar, uso: f64) {
    barra.remove_css_class("carga-alta");
    barra.remove_css_class("carga-critica");
    if uso >= 90.0 {
        barra.add_css_class("carga-critica");
    } else if uso >= 70.0 {
        barra.add_css_class("carga-alta");
    }
}

fn rotulo_montagem(local: &str) -> String {
    if local == "/" {
        "Sistema (/)".to_string()
    } else {
        local.to_string()
    }
}

/// Desenha grade, área e linha de uma série 0..100.
fn desenhar_grafico(
    contexto: &gtk::cairo::Context,
    largura: i32,
    altura: i32,
    serie: &[f32],
    cor: (f64, f64, f64),
) {
    let largura = largura as f64;
    let altura = altura as f64;
    if largura <= 1.0 || altura <= 1.0 {
        return;
    }

    let grade = if adw::StyleManager::default().is_dark() {
        (1.0, 1.0, 1.0, 0.055)
    } else {
        (0.0, 0.0, 0.0, 0.08)
    };
    contexto.set_line_width(1.0);
    for fracao in [0.25_f64, 0.5, 0.75] {
        let y = (altura * fracao).round() + 0.5;
        contexto.set_source_rgba(grade.0, grade.1, grade.2, grade.3);
        let _ = contexto.move_to(0.0, y);
        let _ = contexto.line_to(largura, y);
        let _ = contexto.stroke();
    }

    let pontos = collect::pontos(serie, largura, altura - 2.0);
    if pontos.is_empty() {
        return;
    }

    // Área sob a linha.
    contexto.set_source_rgba(cor.0, cor.1, cor.2, 0.16);
    let _ = contexto.move_to(0.0, altura);
    for (x, y) in &pontos {
        let _ = contexto.line_to(*x, *y + 1.0);
    }
    let _ = contexto.line_to(largura, altura);
    let _ = contexto.close_path();
    let _ = contexto.fill();

    // Linha.
    contexto.set_source_rgba(cor.0, cor.1, cor.2, 0.95);
    contexto.set_line_width(1.7);
    contexto.set_line_join(gtk::cairo::LineJoin::Round);
    contexto.set_line_cap(gtk::cairo::LineCap::Round);
    if pontos.len() == 1 {
        let (x, y) = pontos[0];
        let _ = contexto.arc(x, y + 1.0, 2.0, 0.0, std::f64::consts::TAU);
        let _ = contexto.fill();
    } else {
        let primeiro = pontos[0];
        let _ = contexto.move_to(primeiro.0, primeiro.1 + 1.0);
        for (x, y) in pontos.iter().skip(1) {
            let _ = contexto.line_to(*x, *y + 1.0);
        }
        let _ = contexto.stroke();
    }
}

fn linha_processo(
    app: &Rc<App>,
    processo: &collect::ProcessoInfo,
    mem_total: u64,
) -> gtk::ListBoxRow {
    let linha = gtk::ListBoxRow::new();
    linha.set_activatable(false);
    linha.set_selectable(false);

    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    caixa.set_margin_top(7);
    caixa.set_margin_bottom(7);
    caixa.set_margin_start(8);
    caixa.set_margin_end(8);

    let textos = gtk::Box::new(gtk::Orientation::Vertical, 1);
    textos.set_hexpand(true);
    textos.set_valign(gtk::Align::Center);

    let nome = gtk::Label::new(Some(&processo.nome));
    nome.add_css_class("proc-name");
    nome.set_xalign(0.0);
    nome.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let memoria_pct = percentual(processo.memoria, mem_total);
    let detalhe = gtk::Label::new(Some(&format!(
        "PID {} · {} · {} da RAM",
        processo.pid,
        formata_bytes(processo.memoria),
        formata_pct_compacto(memoria_pct)
    )));
    detalhe.add_css_class("proc-detail");
    detalhe.set_xalign(0.0);
    detalhe.set_ellipsize(gtk::pango::EllipsizeMode::End);
    textos.append(&nome);
    textos.append(&detalhe);

    let cpu = gtk::Label::new(Some(&formata_pct_compacto(processo.cpu as f64)));
    cpu.add_css_class("proc-cpu");
    cpu.set_xalign(1.0);
    cpu.set_width_chars(6);
    cpu.set_tooltip_text(Some("Uso de CPU da máquina inteira"));

    let icone = gtk::Image::from_icon_name("process-stop-symbolic");
    let botao = gtk::Button::new();
    botao.set_child(Some(&icone));
    botao.add_css_class("flat");
    botao.add_css_class("kill-button");
    botao.set_valign(gtk::Align::Center);
    botao.set_tooltip_text(Some(&format!(
        "Encerrar “{}” (PID {})",
        processo.nome, processo.pid
    )));
    {
        let app = app.clone();
        let alvo = Alvo::de(processo);
        botao.connect_clicked(move |_| confirmar_encerramento(&app, &alvo));
    }

    caixa.append(&textos);
    caixa.append(&cpu);
    caixa.append(&botao);
    linha.set_child(Some(&caixa));

    if processo.comando.is_empty() {
        linha.set_tooltip_text(Some(&format!(
            "PID {}\nthread do kernel, sem linha de comando",
            processo.pid
        )));
    } else {
        linha.set_tooltip_text(Some(&processo.comando));
    }

    linha
}

/// Pergunta antes de encerrar. O pedido vai para a thread de coleta, que
/// valida o início do processo antes de mandar SIGTERM.
fn confirmar_encerramento(app: &Rc<App>, alvo: &Alvo) {
    let dialogo = adw::MessageDialog::new(
        Some(&app.janela),
        Some(&format!("Encerrar “{}”?", alvo.nome)),
        Some(&format!(
            "O processo {} receberá SIGTERM e terá alguns segundos para salvar o que estiver aberto. Alterações não salvas podem ser perdidas.",
            alvo.pid
        )),
    );
    dialogo.add_response("cancelar", "Cancelar");
    dialogo.add_response("encerrar", "Encerrar");
    dialogo.set_response_appearance("encerrar", adw::ResponseAppearance::Destructive);
    dialogo.set_default_response(Some("cancelar"));
    dialogo.set_close_response("cancelar");

    let app = app.clone();
    let alvo = alvo.clone();
    dialogo.connect_response(None, move |dialogo, resposta| {
        if resposta == "encerrar" {
            let enviado = app.sessao.borrow().enviar(Comando::Encerrar(alvo.clone()));
            if !enviado {
                {
                    let mut sessao = app.sessao.borrow_mut();
                    sessao.vivo = false;
                    sessao.eventos = None;
                    sessao.comandos = None;
                }
                app.mostrar_erro(
                    "A coleta está parada; não foi possível encerrar o processo.",
                );
            }
        }
        dialogo.close();
    });

    dialogo.present();
}