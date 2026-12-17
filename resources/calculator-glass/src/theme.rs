//! Paleta Roseus e tema do rust-glass para a UI de vidro.
//!
//! As cores repetem os tokens do pack da distro (o mesmo bloco de
//! `resources/*/src/theme.rs` e de `scripts/gen-assets.py`): grafite escuro,
//! tinta, rosa `#e978a0` e os sinais de LED. O fundo da janela e uma
//! composicao ameixa -> rosa para o vidro ter cor para refratar; os paineis
//! usam os presets do rust-glass (regular/thick) em tema escuro, sem material
//! proprietario.
//!
//! Fontes: o `TextEngine` do rust-glass ja escolhe a fonte de interface da
//! plataforma na ordem "Inter" antes de Cantarell/Noto/DejaVu e "JetBrains
//! Mono" antes de DejaVu Sans Mono; na Roseus os pacotes `fonts-inter` e
//! `fonts-jetbrains-mono` estao no metapacote `roseus-desktop`, entao a UI
//! sai em Inter + JetBrains Mono como o app GTK. Nao forcar o nome aqui evita
//! tofu em host de teste sem essas fontes.

use calc_core::APP_NAME;
use rust_glass::prelude::*;

// Tokens do pack (identicos a resources/calculator/crates/calculator-gtk/src/theme.rs).
pub const ROSE: Color = Color::hex(0xe978a0);
pub const ROSE_SOFT: Color = Color::hex(0xf4a9c6);
pub const ROSE_LIGHT: Color = Color::hex(0xffc4d6);
pub const INK: Color = Color::hex(0x0e0e10);

pub const TEXT: Color = Color::hex(0xf2f3f5);
pub const TEXT_2: Color = Color::hex(0x9a9ca3);
pub const TEXT_3: Color = Color::hex(0x72747c);
pub const TEXT_4: Color = Color::hex(0x55575e);
pub const CORAL: Color = Color::hex(0xff5a5f);

// Papel de parede da sessao (scripts/gen-assets.py: PLUM_DARK, PLUM, ROSE_DEEP).
pub const PLUM_DARK: Color = Color::hex(0x1a0f16);
pub const PLUM: Color = Color::hex(0x3a1d2d);
pub const ROSE_DEEP: Color = Color::hex(0x8e2f5a);

// Superficies do app GTK que viram preenchimentos sobre o vidro.
pub const BG_DISPLAY_TOP: Color = Color::hex(0x202126);
pub const BG_DISPLAY_BOTTOM: Color = Color::hex(0x17181b);
pub const BG_KEY: Color = Color::hex(0x2e3036);
pub const BG_KEY_OP: Color = Color::hex(0x373941);

/// Aplica o tema Roseus ao contexto da janela. Chamado no `setup`.
pub fn apply(ctx: &mut Context) {
    ctx.theme.dark = true;
    ctx.theme.accent = ROSE;
    ctx.theme.body_size = 14.0;
    ctx.theme.caption_size = 11.0;
    ctx.theme.title_size = 22.0;
    ctx.theme.control_height = 36.0;
    ctx.theme.spacing = 10.0;
    // glass_tint fica no padrao (0.35), para o qual os presets sao afinados.
    // Regular/thick ganham so um toque de dispersao a mais, deixando o arco-
    // iris da borda um pouco mais presente como no restante do pack.
    ctx.theme.regular = Material {
        dispersion: 0.13,
        ..Material::REGULAR
    };
    ctx.theme.thick = Material {
        dispersion: 0.12,
        saturation: 1.55,
        ..Material::THICK
    };
}

/// Opcoes da janela principal: 1000x540, minimo 900x500 (cabe em 1024x600
/// como o app GTK), titulo "Calculadora" e barra de titulo seguindo o tema.
pub fn window_options() -> Options {
    Options {
        title: APP_NAME.into(),
        size: (1000.0, 540.0),
        min_size: (900.0, 500.0),
        low_power: true,
        title_bar_follows_theme: true,
        ..Default::default()
    }
}
