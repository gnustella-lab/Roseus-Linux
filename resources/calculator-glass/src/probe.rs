//! Sonda de GPU da UI de vidro.
//!
//! O `run()` do rust-glass so' devolve erro depois de tentar criar janela,
//! superficie e adapter — e quando a maquina nao tem Vulkan/DX12/Metal (VM
//! com lavapipe, driver quebrado) isso pode demorar ou pegar um adapter de
//! CPU. A sonda consulta o wgpu (mesma versao 30 do vendor) numa thread
//! propria com prazo, antes de qualquer janela existir, e diz se o adapter e'
//! de CPU. O `main` transforma "sem adapter" ou "so' CPU" (quando chamado pelo
//! launcher) em `EXIT_NO_GPU`, que o launcher usa para cair no GTK.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Prazo da sonda antes de desistir (driver travado, sem resposta).
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

/// Resultado da sonda: descricao legivel do adapter e se ele e' de CPU.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterInfo {
    /// Nome, backend e tipo, ex.: "Intel(R) UHD Graphics (Vulkan, IntegratedGpu)".
    pub description: String,
    /// `true` para adapter de CPU (lavapipe/llvmpipe/WARP), que e' o que
    /// aparece em VM sem GPU real e nao serve para o modo `auto`.
    pub cpu: bool,
}

/// Procura um adapter grafico com [`PROBE_TIMEOUT`] de prazo.
///
/// `Ok` traz o adapter encontrado, mesmo que seja de CPU (quem decide se
/// aceita e' o chamador). `Err` traz o motivo em portugues, pronto para o
/// stderr.
pub fn probe_adapter() -> Result<AdapterInfo, String> {
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("roseus-gpu-probe".into())
        .spawn(move || {
            let _ = tx.send(probe_blocking());
        })
        .map_err(|error| format!("nao foi possivel iniciar a sonda de GPU: {error}"))?;
    match rx.recv_timeout(PROBE_TIMEOUT) {
        Ok(result) => result,
        Err(_) => Err(format!(
            "sonda de GPU sem resposta em {}s",
            PROBE_TIMEOUT.as_secs()
        )),
    }
}

fn probe_blocking() -> Result<AdapterInfo, String> {
    // Mesma construcao do Gpu::instance() do rust-glass (vendor/rust-glass/
    // src/gpu/mod.rs): backends primarios (Vulkan/DX12/Metal) e, em release,
    // sem camadas de validacao.
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::PRIMARY;
    if cfg!(not(debug_assertions)) {
        desc.flags = wgpu::InstanceFlags::empty();
    }
    let instance = wgpu::Instance::new(desc.with_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: None,
        ..Default::default()
    }))
    .map_err(|error| format!("nenhum adapter grafico: {error}"))?;
    let info = adapter.get_info();
    let cpu = matches!(info.device_type, wgpu::DeviceType::Cpu);
    let description = format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type);
    Ok(AdapterInfo { description, cpu })
}
