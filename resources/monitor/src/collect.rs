//! Coleta de dados e lógica pura do Monitor do Sistema.
//!
//! Nada aqui conhece GTK: o `Coletor` conversa com o `sysinfo` e devolve um
//! `Snapshot`; `Historico`, a ordenação, a busca e as proteções do
//! encerramento são funções puras cobertas por testes que rodam sem display.
//! A UI (`main.rs`) apenas desenha o que chega pronto.
//!
//! Decisões que valem explicar:
//!
//! - **`sysinfo` em vez de ler `/proc`.** O parser de `/proc` é fácil de errar
//!   (campos que mudam entre kernels, `cpuN` esparso, `MemAvailable`
//!   calculado diferente). A crate já trata isso.
//! - **CPU de processo normalizada pela máquina.** O `sysinfo` devolve o uso
//!   em relação a um núcleo e o valor passa de 100% em máquinas com vários
//!   núcleos. Dividir pelo número de núcleos deixa a coluna comparável à CPU
//!   global.
//! - **Encerrar valida o início do processo.** Entre mostrar a linha e clicar
//!   em "Encerrar", o processo pode morrer e o PID ser reaproveitado pelo
//!   kernel. Comparar `start_time` com o valor mostrado na tela evita mandar
//!   SIGTERM para o programa errado.
//! - **O encerramento usa um `System` novo.** Assim o `start_time` é lido do
//!   kernel na hora, sem reaproveitar uma entrada velha do mapa.

use std::collections::hash_map::DefaultHasher;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use sysinfo::{
    CpuRefreshKind, Disks, MemoryRefreshKind, Networks, Pid, ProcessRefreshKind,
    ProcessesToUpdate, RefreshKind, Signal, System, UpdateKind,
};

/// O que ler de cada processo. Sem `without_tasks` o sysinfo devolve também cada
/// thread, com a memória do processo inteiro repetida em todas.
fn leitura_de_processos() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .with_cmd(UpdateKind::Always)
        .without_tasks()
}

/// Quantas amostras o gráfico guarda: 120 a uma por segundo = 2 minutos.
pub const HISTORICO_LEN: usize = 120;
/// Linhas exibidas sem busca ativa.
pub const MAX_SEM_BUSCA: usize = 30;
/// Teto de linhas quando há busca ativa.
pub const MAX_BUSCA: usize = 120;

/// Um processo como a lista mostra.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessoInfo {
    pub pid: u32,
    pub nome: String,
    /// Percentual da máquina (0..100), não de um núcleo.
    pub cpu: f32,
    pub memoria: u64,
    /// Início do processo em segundos desde a epoch, como o kernel reporta.
    /// É a identidade usada para não confundir PIDs reaproveitados.
    pub inicio: u64,
    /// Linha de comando, truncada; vazia para threads de kernel.
    pub comando: String,
}

/// Um ponto de montagem com espaço total maior que zero.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscoInfo {
    pub local: String,
    pub sistema: String,
    pub dispositivo: String,
    pub total: u64,
    pub usado: u64,
}

/// Uma leitura completa, sem referência a nada do `sysinfo`.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub cpu_global: f32,
    /// Uso de cada núcleo, 0..100.
    pub cpus: Vec<f32>,
    pub nucleos: usize,
    /// Carga média de 1 minuto.
    pub carga: f64,
    pub mem_total: u64,
    pub mem_usada: u64,
    pub swap_total: u64,
    pub swap_usada: u64,
    pub discos: Vec<DiscoInfo>,
    /// Bytes recebidos por segundo, todas as interfaces menos a `lo`.
    pub rx_s: f64,
    /// Bytes enviados por segundo, mesma soma.
    pub tx_s: f64,
    /// Quantas interfaces contribuem para as taxas.
    pub interfaces: usize,
    pub processos: Vec<ProcessoInfo>,
}

/// A identidade de um processo no momento em que a linha foi desenhada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alvo {
    pub pid: u32,
    pub inicio: u64,
    pub nome: String,
}

impl Alvo {
    pub fn de(processo: &ProcessoInfo) -> Self {
        Self {
            pid: processo.pid,
            inicio: processo.inicio,
            nome: processo.nome.clone(),
        }
    }
}

/// Pedidos que a UI manda para a thread de coleta.
#[derive(Debug, Clone)]
pub enum Comando {
    Pausar(bool),
    Encerrar(Alvo),
}

/// O que a thread de coleta devolve para a main loop. Só dados atravessam a
/// fronteira de thread; widgets GTK não são `Send`.
#[derive(Debug)]
pub enum Evento {
    Amostra(Result<Snapshot, String>),
    Encerrado { alvo: Alvo, resultado: Encerramento },
}

/// Critério de ordenação da lista de processos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ordem {
    Cpu,
    Memoria,
    Nome,
    Pid,
}

impl Ordem {
    /// Ordem em que o seletor da UI apresenta os critérios.
    pub const TODAS: [Ordem; 4] = [Ordem::Cpu, Ordem::Memoria, Ordem::Nome, Ordem::Pid];

    /// Direção natural de cada critério: CPU e memória descem, nome e PID
    /// sobem. Trocar o critério reinicia a direção para a que faz sentido.
    pub fn padrao_decrescente(self) -> bool {
        matches!(self, Ordem::Cpu | Ordem::Memoria)
    }
}

/// Por que um encerramento foi recusado antes de qualquer sinal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recusa {
    Inexistente,
    PidReutilizado,
    AutoProtegido,
    ProcessoCritico,
}

/// Resultado de um pedido de encerramento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encerramento {
    Pedido,
    Inexistente,
    PidReutilizado,
    AutoProtegido,
    ProcessoCritico,
    SemPermissao,
}

impl Encerramento {
    /// Mensagem curta para o toast, em PT-BR.
    pub fn frase(self, alvo: &Alvo) -> String {
        match self {
            Encerramento::Pedido => {
                format!("SIGTERM enviado ao processo {} ({}).", alvo.pid, alvo.nome)
            }
            Encerramento::Inexistente => {
                format!("O processo {} já tinha saído.", alvo.pid)
            }
            Encerramento::PidReutilizado => format!(
                "O PID {} agora pertence a outro processo. Nada foi encerrado.",
                alvo.pid
            ),
            Encerramento::AutoProtegido => {
                "O monitor não encerra o próprio processo.".to_string()
            }
            Encerramento::ProcessoCritico => {
                "O PID 1 é o processo do sistema e não é encerrado por aqui.".to_string()
            }
            Encerramento::SemPermissao => {
                format!("Sem permissão para encerrar o processo {}.", alvo.pid)
            }
        }
    }
}

/// Guarda as fontes de dados entre amostras.
pub struct Coletor {
    sys: System,
    discos: Disks,
    redes: Networks,
    /// (bytes recebidos, bytes enviados, instante) da amostra anterior.
    anterior: Option<(u64, u64, Instant)>,
}

impl Coletor {
    pub fn new() -> Self {
        // A leitura inicial já popula CPUs, memória e processos e serve de
        // base para o primeiro delta: a amostra seguinte, um segundo depois,
        // produz uso de CPU e de processo válidos.
        let sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything())
                .with_processes(leitura_de_processos()),
        );
        Self {
            sys,
            discos: Disks::new_with_refreshed_list(),
            redes: Networks::new_with_refreshed_list(),
            anterior: None,
        }
    }

    /// Lê tudo uma vez. A primeira chamada devolve taxas de rede em 0.0.
    pub fn sample(&mut self) -> Result<Snapshot, String> {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            leitura_de_processos(),
        );
        self.discos.refresh(true);
        self.redes.refresh(true);

        if self.sys.cpus().is_empty() {
            return Err("O sistema não informou dados de CPU.".to_string());
        }
        let mem_total = self.sys.total_memory();
        if mem_total == 0 {
            return Err("O sistema não informou a memória total.".to_string());
        }

        let nucleos = self.ncores();
        let cpus: Vec<f32> = self
            .sys
            .cpus()
            .iter()
            .map(|c| c.cpu_usage().clamp(0.0, 100.0))
            .collect();

        let (rx_total, tx_total) = somar_rede(&self.redes);
        let agora = Instant::now();
        let (rx_s, tx_s) = match self.anterior {
            Some((rx_antes, tx_antes, instante)) => {
                let secs = agora.duration_since(instante).as_secs_f64();
                (taxa(rx_total, rx_antes, secs), taxa(tx_total, tx_antes, secs))
            }
            None => (0.0, 0.0),
        };
        self.anterior = Some((rx_total, tx_total, agora));

        let processos: Vec<ProcessoInfo> = self
            .sys
            .processes()
            .iter()
            .map(|(pid, processo)| {
                let comando = processo
                    .cmd()
                    .iter()
                    .map(|arg| arg.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join(" ");
                ProcessoInfo {
                    pid: pid.as_u32(),
                    nome: truncar(&processo.name().to_string_lossy(), 64),
                    cpu: cpu_normalizada(processo.cpu_usage(), nucleos),
                    memoria: processo.memory(),
                    inicio: processo.start_time(),
                    comando: truncar(comando.trim(), 180),
                }
            })
            .collect();

        let mut discos: Vec<DiscoInfo> = self
            .discos
            .list()
            .iter()
            .filter_map(|disco| {
                let total = disco.total_space();
                let sistema = disco.file_system().to_string_lossy().to_string();
                let dispositivo = disco.name().to_string_lossy().to_string();
                if !disco_relevante(total, &sistema, &dispositivo) {
                    return None;
                }
                Some(DiscoInfo {
                    local: disco.mount_point().display().to_string(),
                    sistema,
                    dispositivo,
                    total,
                    usado: total.saturating_sub(disco.available_space()),
                })
            })
            .collect();
        // "/" primeiro; depois por ponto de montagem, que é como as pessoas
        // procuram a partição.
        discos.sort_by(|a, b| a.local.cmp(&b.local));

        let carga = System::load_average().one;
        let carga = if carga.is_finite() { carga.max(0.0) } else { 0.0 };

        let interfaces = self
            .redes
            .list()
            .keys()
            .filter(|nome| nome.as_str() != "lo")
            .count();

        Ok(Snapshot {
            cpu_global: self.sys.global_cpu_usage().clamp(0.0, 100.0),
            cpus,
            nucleos,
            carga,
            mem_total,
            mem_usada: self.sys.used_memory(),
            swap_total: self.sys.total_swap(),
            swap_usada: self.sys.used_swap(),
            discos,
            rx_s,
            tx_s,
            interfaces,
            processos,
        })
    }

    pub fn ncores(&self) -> usize {
        self.sys.cpus().len().max(1)
    }
}

/// Encerra o processo com SIGTERM, depois de confirmar que o PID ainda é o
/// mesmo processo que a tela mostrou.
pub fn encerrar(alvo: &Alvo) -> Encerramento {
    let pid = Pid::from_u32(alvo.pid);
    let pids = [pid];
    // `System` novo de propósito: nenhuma entrada velha do mapa pode mascarar
    // um PID que o kernel já entregou a outro programa.
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        true,
        ProcessRefreshKind::nothing().with_cpu().without_tasks(),
    );

    let encontrado = sys.process(pid).map(|processo| processo.start_time());
    match verifica_alvo(alvo.pid, alvo.inicio, encontrado, std::process::id()) {
        Ok(()) => {}
        Err(Recusa::Inexistente) => return Encerramento::Inexistente,
        Err(Recusa::PidReutilizado) => return Encerramento::PidReutilizado,
        Err(Recusa::AutoProtegido) => return Encerramento::AutoProtegido,
        Err(Recusa::ProcessoCritico) => return Encerramento::ProcessoCritico,
    }

    let Some(processo) = sys.process(pid) else {
        return Encerramento::Inexistente;
    };
    // SIGTERM dá tempo de salvar; SIGKILL só se a plataforma não conhecer
    // SIGTERM (o `kill` é o fallback suportado em toda parte).
    match processo.kill_with(Signal::Term) {
        Some(true) => Encerramento::Pedido,
        Some(false) => Encerramento::SemPermissao,
        None => {
            if processo.kill() {
                Encerramento::Pedido
            } else {
                Encerramento::SemPermissao
            }
        }
    }
}

/// Decide se o alvo ainda pode receber o sinal. Pura, para poder testar os
/// casos perigosos (PID reaproveitado, PID 1, o próprio monitor) sem matar
/// nada.
pub fn verifica_alvo(
    pid: u32,
    inicio_esperado: u64,
    inicio_atual: Option<u64>,
    proprio_pid: u32,
) -> Result<(), Recusa> {
    if pid == proprio_pid {
        return Err(Recusa::AutoProtegido);
    }
    if pid <= 1 {
        return Err(Recusa::ProcessoCritico);
    }
    match inicio_atual {
        None => Err(Recusa::Inexistente),
        Some(inicio) if inicio != inicio_esperado => Err(Recusa::PidReutilizado),
        Some(_) => Ok(()),
    }
}

/// Histórico circular das amostras para os gráficos.
#[derive(Debug, Clone)]
pub struct Historico {
    capacidade: usize,
    cpu: VecDeque<f32>,
    ram: VecDeque<f32>,
}

impl Historico {
    pub fn nova(capacidade: usize) -> Self {
        Self {
            capacidade: capacidade.max(2),
            cpu: VecDeque::new(),
            ram: VecDeque::new(),
        }
    }

    /// Registra uma amostra. Valores são limitados a 0..100 para o gráfico
    /// não sair da área.
    pub fn registrar(&mut self, cpu: f32, ram: f32) {
        empurrar(&mut self.cpu, cpu, self.capacidade);
        empurrar(&mut self.ram, ram, self.capacidade);
    }

    pub fn cpu(&self) -> Vec<f32> {
        self.cpu.iter().copied().collect()
    }

    pub fn ram(&self) -> Vec<f32> {
        self.ram.iter().copied().collect()
    }

    pub fn medias(&self) -> (f32, f32) {
        (media(&self.cpu), media(&self.ram))
    }

    pub fn limpar(&mut self) {
        self.cpu.clear();
        self.ram.clear();
    }
}

fn empurrar(serie: &mut VecDeque<f32>, valor: f32, capacidade: usize) {
    let valor = if valor.is_finite() {
        valor.clamp(0.0, 100.0)
    } else {
        0.0
    };
    if serie.len() == capacidade {
        serie.pop_front();
    }
    serie.push_back(valor);
}

fn media(serie: &VecDeque<f32>) -> f32 {
    if serie.is_empty() {
        return 0.0;
    }
    serie.iter().copied().sum::<f32>() / serie.len() as f32
}

/// Converte uma série 0..100 em pontos de tela. A última amostra encosta na
/// direita e as anteriores vão para a esquerda, como um gráfico que rola.
pub fn pontos(valores: &[f32], largura: f64, altura: f64) -> Vec<(f64, f64)> {
    if valores.is_empty() || largura <= 0.0 || altura <= 0.0 {
        return Vec::new();
    }
    if valores.len() == 1 {
        return vec![(largura, altura - altura * normaliza(valores[0]))];
    }
    let passo = largura / (valores.len() - 1) as f64;
    valores
        .iter()
        .enumerate()
        .map(|(i, valor)| (i as f64 * passo, altura - altura * normaliza(*valor)))
        .collect()
}

fn normaliza(valor: f32) -> f64 {
    if valor.is_finite() {
        (valor as f64 / 100.0).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Ordena as referências de processos. `decrescente` inverte a direção do
/// critério; o PID desempata sempre no mesmo sentido do critério.
pub fn ordenar(processos: &mut [&ProcessoInfo], ordem: Ordem, decrescente: bool) {
    processos.sort_by(|a, b| {
        let principal = match ordem {
            Ordem::Cpu => a
                .cpu
                .partial_cmp(&b.cpu)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.memoria.cmp(&b.memoria)),
            Ordem::Memoria => a
                .memoria
                .cmp(&b.memoria)
                .then_with(|| a.cpu.partial_cmp(&b.cpu).unwrap_or(std::cmp::Ordering::Equal)),
            Ordem::Nome => a.nome.to_lowercase().cmp(&b.nome.to_lowercase()),
            Ordem::Pid => a.pid.cmp(&b.pid),
        };
        let total = principal.then_with(|| a.pid.cmp(&b.pid));
        if decrescente {
            total.reverse()
        } else {
            total
        }
    });
}

/// Filtra por nome (sem diferenciar caixa) ou por PID. Consulta vazia devolve
/// tudo, mantendo a ordem recebida.
pub fn filtrar<'a>(processos: &[&'a ProcessoInfo], consulta: &str) -> Vec<&'a ProcessoInfo> {
    let termo = consulta.trim().to_lowercase();
    processos
        .iter()
        .copied()
        .filter(|processo| {
            termo.is_empty()
                || processo.nome.to_lowercase().contains(&termo)
                || processo.pid.to_string().contains(&termo)
        })
        .collect()
}

/// Quantas linhas a lista mostra: a busca libera mais resultados que a visão
/// padrão, que fica enxuta.
pub fn limite_lista(filtrando: bool) -> usize {
    if filtrando {
        MAX_BUSCA
    } else {
        MAX_SEM_BUSCA
    }
}

/// Assinatura do que está desenhado. A UI só reconstrói as linhas quando essa
/// chave muda; sem isso, cada tick recriaria dezenas de widgets à toa.
pub fn chave_lista(processos: &[&ProcessoInfo]) -> u64 {
    let mut hasher = DefaultHasher::new();
    processos.len().hash(&mut hasher);
    for processo in processos {
        processo.pid.hash(&mut hasher);
        processo.inicio.hash(&mut hasher);
        processo.nome.hash(&mut hasher);
        processo.memoria.hash(&mut hasher);
        let cpu = (processo.cpu.clamp(0.0, 100.0) * 10.0).round() as i32;
        cpu.hash(&mut hasher);
    }
    hasher.finish()
}

/// Soma os contadores acumulados de todas as interfaces, menos loopback.
fn somar_rede(redes: &Networks) -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;
    for (nome, dados) in redes.list() {
        if nome == "lo" {
            continue;
        }
        rx = rx.saturating_add(dados.total_received());
        tx = tx.saturating_add(dados.total_transmitted());
    }
    (rx, tx)
}

/// taxa = delta / segundos. Contador que diminuiu (interface recriada) ou
/// intervalo inválido resultam em 0.0.
pub fn taxa(depois: u64, antes: u64, secs: f64) -> f64 {
    if !secs.is_finite() || secs <= 0.0 || depois < antes {
        return 0.0;
    }
    (depois - antes) as f64 / secs
}

/// Converte o uso bruto de um processo (relativo a um núcleo, podendo passar
/// de 100%) em fatia da máquina.
pub fn cpu_normalizada(bruto: f32, nucleos: usize) -> f32 {
    if nucleos == 0 || !bruto.is_finite() {
        return 0.0;
    }
    (bruto / nucleos as f32).clamp(0.0, 100.0)
}

/// Um ponto de montagem que vale mostrar: tem espaço e não é um sistema de
/// arquivos virtual nem um laço (snap, squashfs de live, tmpfs de /run).
pub fn disco_relevante(total: u64, sistema: &str, dispositivo: &str) -> bool {
    if total == 0 {
        return false;
    }
    let sistema = sistema.to_ascii_lowercase();
    let virtual_ = matches!(
        sistema.as_str(),
        "squashfs"
            | "tmpfs"
            | "devtmpfs"
            | "ramfs"
            | "proc"
            | "sysfs"
            | "cgroup"
            | "cgroup2"
            | "devpts"
            | "mqueue"
            | "securityfs"
            | "debugfs"
            | "tracefs"
            | "pstore"
            | "bpf"
            | "configfs"
            | "fusectl"
            | "hugetlbfs"
            | "autofs"
            | "binfmt_misc"
            | "efivarfs"
    );
    if virtual_ {
        return false;
    }
    !dispositivo.starts_with("/dev/loop")
}

/// Trunca por caracteres, não por bytes: cortar uma string UTF-8 no meio de
/// um acento entraria em pânico no Rust.
pub fn truncar(texto: &str, max: usize) -> String {
    if texto.chars().count() <= max {
        return texto.to_string();
    }
    let mut saida: String = texto.chars().take(max).collect();
    saida.push('…');
    saida
}

fn com_virgula(texto: String) -> String {
    texto.replace('.', ",")
}

/// Percentual com uma casa, em formato brasileiro.
pub fn formata_pct(valor: f64) -> String {
    let valor = if valor.is_finite() {
        valor.clamp(0.0, 100.0)
    } else {
        0.0
    };
    com_virgula(format!("{valor:.1}%"))
}

/// Percentual compacto: inteiro a partir de 10%, uma casa abaixo disso.
pub fn formata_pct_compacto(valor: f64) -> String {
    let valor = if valor.is_finite() {
        valor.clamp(0.0, 100.0)
    } else {
        0.0
    };
    if valor >= 10.0 {
        format!("{valor:.0}%")
    } else {
        com_virgula(format!("{valor:.1}%"))
    }
}

/// Bytes em unidade legível, com vírgula decimal.
pub fn formata_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let valor = bytes as f64;
    if valor >= GIB {
        com_virgula(format!("{:.1} GiB", valor / GIB))
    } else if valor >= MIB {
        com_virgula(format!("{:.1} MiB", valor / MIB))
    } else if valor >= KIB {
        com_virgula(format!("{:.0} KiB", valor / KIB))
    } else {
        format!("{bytes} B")
    }
}

/// Taxa de rede legível: B/s abaixo de 1 KiB/s, KiB/s até 1 MiB/s e MiB/s
/// acima disso.
pub fn formata_taxa(bytes_por_seg: f64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    let valor = if bytes_por_seg.is_finite() && bytes_por_seg > 0.0 {
        bytes_por_seg
    } else {
        0.0
    };
    if valor >= MIB {
        com_virgula(format!("{:.1} MiB/s", valor / MIB))
    } else if valor >= 10.0 * KIB {
        format!("{:.0} KiB/s", valor / KIB)
    } else if valor >= KIB {
        com_virgula(format!("{:.1} KiB/s", valor / KIB))
    } else {
        format!("{valor:.0} B/s")
    }
}

/// Fração 0..100 segura contra divisão por zero.
pub fn percentual(parte: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        (parte as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn threads_nao_aparecem_como_processos() {
        let (fim, espera) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("thread-de-teste".into())
            .spawn(move || {
                let _ = espera.recv();
            })
            .unwrap();
        let amostra = Coletor::new().sample().unwrap();
        fim.send(()).unwrap();
        thread.join().unwrap();
        assert!(amostra.processos.iter().any(|p| p.pid == std::process::id()));
        assert!(amostra.processos.iter().all(|p| p.nome != "thread-de-teste"));
    }

    fn processo(pid: u32, nome: &str, cpu: f32, memoria: u64, inicio: u64) -> ProcessoInfo {
        ProcessoInfo {
            pid,
            nome: nome.to_string(),
            cpu,
            memoria,
            inicio,
            comando: nome.to_string(),
        }
    }

    fn referencias(processos: &[ProcessoInfo]) -> Vec<&ProcessoInfo> {
        processos.iter().collect()
    }

    #[test]
    fn bytes_em_unidades() {
        assert_eq!(formata_bytes(0), "0 B");
        assert_eq!(formata_bytes(512), "512 B");
        assert_eq!(formata_bytes(800 * 1024), "800 KiB");
        assert_eq!(formata_bytes(1024 * 1024 * 1024), "1,0 GiB");
        assert_eq!(formata_bytes(3 * 1024 * 1024 * 1024 / 2), "1,5 GiB");
    }

    #[test]
    fn taxas_de_rede() {
        assert_eq!(formata_taxa(0.0), "0 B/s");
        assert_eq!(formata_taxa(812.0), "812 B/s");
        assert_eq!(formata_taxa(812.0 * 1024.0), "812 KiB/s");
        assert_eq!(formata_taxa(2.5 * 1024.0), "2,5 KiB/s");
        assert_eq!(formata_taxa(1.5 * 1024.0 * 1024.0), "1,5 MiB/s");
        assert_eq!(formata_taxa(f64::NAN), "0 B/s");
        assert_eq!(formata_taxa(-10.0), "0 B/s");
    }

    #[test]
    fn delta_de_taxa() {
        assert_eq!(taxa(2000, 1000, 2.0), 500.0);
        assert_eq!(taxa(100, 1000, 1.0), 0.0);
        assert_eq!(taxa(2000, 1000, 0.0), 0.0);
        assert_eq!(taxa(2000, 1000, -1.0), 0.0);
    }

    #[test]
    fn percentuais() {
        assert_eq!(formata_pct(12.34), "12,3%");
        assert_eq!(formata_pct(0.04), "0,0%");
        assert_eq!(formata_pct_compacto(9.94), "9,9%");
        assert_eq!(formata_pct_compacto(23.6), "24%");
        assert_eq!(formata_pct_compacto(100.0), "100%");
        assert_eq!(percentual(1, 3).round(), 33.0);
        assert_eq!(percentual(5, 0), 0.0);
        assert_eq!(percentual(5, 2), 100.0);
    }

    #[test]
    fn truncar_nao_quebra_utf8() {
        assert_eq!(truncar("abcdef", 3), "abc…");
        assert_eq!(truncar("ação", 2), "aç…");
        assert_eq!(truncar("ação", 10), "ação");
        assert_eq!(truncar("ação", 0), "…");
    }

    #[test]
    fn normalizacao_por_nucleo() {
        assert_eq!(cpu_normalizada(800.0, 8), 100.0);
        assert_eq!(cpu_normalizada(400.0, 8), 50.0);
        assert_eq!(cpu_normalizada(-5.0, 4), 0.0);
        assert_eq!(cpu_normalizada(1000.0, 4), 100.0);
        assert_eq!(cpu_normalizada(f32::NAN, 4), 0.0);
    }

    #[test]
    fn ponto_de_montagem_relevante() {
        assert!(!disco_relevante(0, "ext4", "/dev/sda1"));
        assert!(!disco_relevante(8 << 30, "tmpfs", "tmpfs"));
        assert!(!disco_relevante(8 << 30, "squashfs", "/dev/loop0"));
        assert!(!disco_relevante(8 << 30, "ext4", "/dev/loop3"));
        assert!(disco_relevante(8 << 30, "ext4", "/dev/nvme0n1p2"));
        assert!(disco_relevante(8 << 30, "btrfs", "/dev/sda2"));
        assert!(disco_relevante(8 << 30, "overlay", "overlay"));
    }

    #[test]
    fn historico_limita_e_ordena() {
        let mut historico = Historico::nova(3);
        for valor in 1..=4 {
            historico.registrar(valor as f32, valor as f32 * 2.0);
        }
        assert_eq!(historico.cpu(), vec![2.0, 3.0, 4.0]);
        assert_eq!(historico.ram(), vec![4.0, 6.0, 8.0]);
        assert_eq!(historico.cpu().len(), 3);
    }

    #[test]
    fn historico_clampa_e_media() {
        let mut historico = Historico::nova(4);
        assert_eq!(historico.medias(), (0.0, 0.0));
        historico.registrar(-10.0, 250.0);
        assert_eq!(historico.cpu(), vec![0.0]);
        assert_eq!(historico.ram(), vec![100.0]);
        let mut outro = Historico::nova(4);
        outro.registrar(10.0, 0.0);
        outro.registrar(20.0, 0.0);
        outro.registrar(30.0, 0.0);
        assert_eq!(outro.medias().0, 20.0);
    }

    #[test]
    fn pontos_do_grafico() {
        assert!(pontos(&[], 100.0, 50.0).is_empty());
        assert_eq!(pontos(&[50.0], 100.0, 50.0), vec![(100.0, 25.0)]);
        let grafico = pontos(&[0.0, 100.0], 100.0, 50.0);
        assert_eq!(grafico, vec![(0.0, 50.0), (100.0, 0.0)]);
        let grafico = pontos(&[-50.0, 150.0], 100.0, 50.0);
        assert_eq!(grafico, vec![(0.0, 50.0), (100.0, 0.0)]);
    }

    #[test]
    fn direcao_padrao_por_criterio() {
        assert!(Ordem::Cpu.padrao_decrescente());
        assert!(Ordem::Memoria.padrao_decrescente());
        assert!(!Ordem::Nome.padrao_decrescente());
        assert!(!Ordem::Pid.padrao_decrescente());
    }

    #[test]
    fn ordenar_por_cpu_e_memoria() {
        let lista = vec![
            processo(1, "a", 1.0, 100, 10),
            processo(2, "b", 9.0, 50, 11),
            processo(3, "c", 5.0, 900, 12),
        ];
        let mut refs = referencias(&lista);
        ordenar(&mut refs, Ordem::Cpu, true);
        assert_eq!(refs.iter().map(|p| p.pid).collect::<Vec<_>>(), vec![2, 3, 1]);

        let mut refs = referencias(&lista);
        ordenar(&mut refs, Ordem::Memoria, false);
        assert_eq!(refs.iter().map(|p| p.pid).collect::<Vec<_>>(), vec![2, 1, 3]);
    }

    #[test]
    fn ordenar_por_nome_ignora_caixa() {
        let lista = vec![
            processo(1, "zeta", 0.0, 0, 1),
            processo(2, "Alfa", 0.0, 0, 2),
            processo(3, "beta", 0.0, 0, 3),
        ];
        let mut refs = referencias(&lista);
        ordenar(&mut refs, Ordem::Nome, false);
        assert_eq!(
            refs.iter().map(|p| p.nome.as_str()).collect::<Vec<_>>(),
            vec!["Alfa", "beta", "zeta"]
        );
    }

    #[test]
    fn ordenar_por_pid_decrescente() {
        let lista = vec![
            processo(3, "c", 0.0, 0, 1),
            processo(1, "a", 0.0, 0, 2),
            processo(2, "b", 0.0, 0, 3),
        ];
        let mut refs = referencias(&lista);
        ordenar(&mut refs, Ordem::Pid, true);
        assert_eq!(refs.iter().map(|p| p.pid).collect::<Vec<_>>(), vec![3, 2, 1]);
    }

    #[test]
    fn busca_por_nome_e_pid() {
        let lista = vec![
            processo(100, "firefox", 0.0, 0, 1),
            processo(42, "Xorg", 0.0, 0, 2),
            processo(7, "bash", 0.0, 0, 3),
        ];
        let refs = referencias(&lista);

        let achados = filtrar(&refs, "FI");
        assert_eq!(achados.len(), 1);
        assert_eq!(achados[0].pid, 100);

        let achados = filtrar(&refs, "42");
        assert_eq!(achados.len(), 1);
        assert_eq!(achados[0].nome, "Xorg");

        let achados = filtrar(&refs, "org");
        assert_eq!(achados.len(), 1);
        assert_eq!(achados[0].pid, 42);

        assert_eq!(filtrar(&refs, "").len(), 3);
        assert_eq!(filtrar(&refs, "   ").len(), 3);
        assert_eq!(filtrar(&refs, "nada").len(), 0);
    }

    #[test]
    fn limite_da_lista() {
        assert_eq!(limite_lista(false), MAX_SEM_BUSCA);
        assert_eq!(limite_lista(true), MAX_BUSCA);
        assert!(MAX_BUSCA > MAX_SEM_BUSCA);
    }

    #[test]
    fn assinatura_da_lista() {
        let lista = vec![
            processo(1, "a", 1.0, 100, 10),
            processo(2, "b", 2.0, 200, 20),
        ];
        let refs = referencias(&lista);
        assert_eq!(chave_lista(&refs), chave_lista(&refs));

        let mut mudou = refs.clone();
        mudou.swap(0, 1);
        assert_ne!(chave_lista(&refs), chave_lista(&mudou));

        let mut cpu_mudou = lista.clone();
        cpu_mudou[0].cpu = 5.0;
        let refs_cpu = referencias(&cpu_mudou);
        assert_ne!(chave_lista(&refs), chave_lista(&refs_cpu));
    }

    #[test]
    fn protecao_do_alvo() {
        assert_eq!(verifica_alvo(1234, 100, Some(100), 999), Ok(()));
        assert_eq!(
            verifica_alvo(1234, 100, Some(101), 999),
            Err(Recusa::PidReutilizado)
        );
        assert_eq!(
            verifica_alvo(1234, 100, None, 999),
            Err(Recusa::Inexistente)
        );
        assert_eq!(
            verifica_alvo(999, 100, Some(100), 999),
            Err(Recusa::AutoProtegido)
        );
        assert_eq!(
            verifica_alvo(1, 0, Some(0), 999),
            Err(Recusa::ProcessoCritico)
        );
    }

    #[test]
    fn frases_de_encerramento() {
        let alvo = Alvo {
            pid: 4242,
            inicio: 100,
            nome: "firefox".to_string(),
        };
        assert!(Encerramento::Pedido.frase(&alvo).contains("4242"));
        assert!(Encerramento::PidReutilizado
            .frase(&alvo)
            .contains("outro processo"));
        assert!(Encerramento::SemPermissao.frase(&alvo).contains("permissão"));
    }

    #[test]
    fn alvo_copia_identidade() {
        let processo = processo(77, "bash", 1.0, 10, 123456);
        let alvo = Alvo::de(&processo);
        assert_eq!(alvo.pid, 77);
        assert_eq!(alvo.inicio, 123456);
        assert_eq!(alvo.nome, "bash");
    }
}