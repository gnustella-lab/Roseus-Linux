//! Página Opções avançadas (T4-05).
//!
//! Ajusta sistema de arquivos, criptografia LUKS1, LVM e tipo de swap. Todas as
//! opções são atualizadas imediatamente no AppState e nunca bloqueiam o
//! avanço; incompatibilidades conhecidas são explicadas em avisos inline.

use gtk::prelude::*;
use setup_plan::{Filesystem, SwapKind};
use setup_ui_kit::widgets::{titled_card, Callout, Page};

use crate::app::AppContext;
use crate::state::PageId;

fn pick(pt: bool, pt_text: &'static str, en_text: &'static str) -> &'static str {
    if pt {
        pt_text
    } else {
        en_text
    }
}

fn fs_index(filesystem: Filesystem) -> u32 {
    match filesystem {
        Filesystem::Btrfs => 1,
        Filesystem::Xfs => 2,
        Filesystem::F2fs => 3,
        Filesystem::Ext4 => 0,
        _ => 0,
    }
}

fn fs_from_index(index: u32) -> Filesystem {
    match index {
        1 => Filesystem::Btrfs,
        2 => Filesystem::Xfs,
        3 => Filesystem::F2fs,
        _ => Filesystem::Ext4,
    }
}

fn fs_description(pt: bool, filesystem: Filesystem) -> &'static str {
    match filesystem {
        Filesystem::Ext4 => pick(
            pt,
            "Estável e compatível. Sem o Roseus Voltar, que desfaz atualizações.",
            "Stable and compatible. Without Roseus Voltar, which undoes updates.",
        ),
        Filesystem::Btrfs => pick(
            pt,
            "Recomendado. Guarda um ponto de volta antes de cada atualização e comprime os arquivos.",
            "Recommended. Keeps a restore point before each update and compresses files.",
        ),
        Filesystem::Xfs => pick(
            pt,
            "Bom desempenho com arquivos grandes. Não permite reduzir o sistema de arquivos.",
            "Good performance with large files. Does not support shrinking the file system.",
        ),
        Filesystem::F2fs => pick(
            pt,
            "Otimizado para unidades flash e cartões.",
            "Optimized for flash storage and cards.",
        ),
        _ => pick(
            pt,
            "Estável e compatível. Recomendado para uso geral.",
            "Stable and compatible. Recommended for general use.",
        ),
    }
}

fn swap_index(swap: SwapKind) -> u32 {
    match swap {
        SwapKind::None => 0,
        SwapKind::Small => 1,
        SwapKind::Suspend => 2,
        SwapKind::File => 3,
    }
}

fn swap_from_index(index: u32) -> SwapKind {
    match index {
        1 => SwapKind::Small,
        2 => SwapKind::Suspend,
        3 => SwapKind::File,
        _ => SwapKind::None,
    }
}

fn swap_description(pt: bool, swap: SwapKind) -> &'static str {
    match swap {
        SwapKind::None => pick(
            pt,
            "Não cria área de troca.",
            "Does not create swap space.",
        ),
        SwapKind::Small => pick(
            pt,
            "Área pequena de 2 GiB para aliviar pressão de memória.",
            "Small 2 GiB area to ease memory pressure.",
        ),
        SwapKind::Suspend => pick(
            pt,
            "Permite hibernar: o tamanho acompanha a memória RAM. A hibernação não funciona com o Secure Boot ativo.",
            "Enables hibernation: the size follows the RAM. Hibernation does not work while Secure Boot is enabled.",
        ),
        SwapKind::File => pick(
            pt,
            "Cria um arquivo dentro do sistema de arquivos raiz. Não é suportado em Btrfs.",
            "Creates a file inside the root file system. Not supported on Btrfs.",
        ),
    }
}

fn text_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_wrap(true);
    label
}

pub fn build(ctx: &AppContext) -> gtk::Widget {
    let state = ctx.state();
    let pt = ctx.is_pt();

    let title = ctx.tr("disk.advanced");
    let subtitle = pick(
        pt,
        "Ajuste o sistema de arquivos, a criptografia e o swap. As opções padrão funcionam para a maioria dos casos.",
        "Adjust the file system, encryption and swap. Defaults work for most cases.",
    );
    let page = Page::new(&title, subtitle);
    page.set_back_label(&ctx.tr("nav.back"));
    page.set_next_label(&ctx.tr("nav.continue"));

    // -----------------------------------------------------------------
    // Sistema de arquivos
    // -----------------------------------------------------------------
    let fs_body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    fs_body.set_hexpand(true);

    let fs_label = gtk::Label::new(Some(pick(
        pt,
        "_Sistema de arquivos",
        "_File system",
    )));
    fs_label.set_use_underline(true);
    fs_label.set_xalign(0.0);
    fs_label.set_hexpand(true);
    fs_label.set_wrap(true);

    let fs_dropdown = gtk::DropDown::from_strings(&["Ext4", "Btrfs", "Xfs", "F2fs"]);
    fs_dropdown.set_hexpand(true);
    fs_dropdown.set_selected(fs_index(state.filesystem));
    fs_label.set_mnemonic_widget(Some(&fs_dropdown));

    let fs_hint = text_label(pick(
        pt,
        "Sistema de arquivos para a raiz e as partições novas.",
        "File system for root and new partitions.",
    ));
    let fs_desc = text_label(fs_description(pt, state.filesystem));

    let btrfs_callout = Callout::info(
        pick(pt, "Subvolumes Btrfs", "Btrfs subvolumes"),
        pick(
            pt,
            "Subvolumes Btrfs padrão: @, @home, @cache, @log, @docker e @libvirt. Os quatro últimos e a pasta pessoal ficam fora dos pontos de volta.",
            "Default Btrfs subvolumes: @, @home, @cache, @log, @docker and @libvirt. The last four and the home folder are left out of restore points.",
        ),
    );
    btrfs_callout.set_visible(state.filesystem == Filesystem::Btrfs);

    fs_body.append(&fs_label);
    fs_body.append(&fs_dropdown);
    fs_body.append(&fs_hint);
    fs_body.append(&fs_desc);
    fs_body.append(&btrfs_callout.widget());

    let fs_card = titled_card(
        pick(pt, "Sistema de arquivos", "File system"),
        None,
        &fs_body,
    );
    page.content().append(&fs_card);

    // -----------------------------------------------------------------
    // Criptografia LUKS1
    // -----------------------------------------------------------------
    let encrypt_body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    encrypt_body.set_hexpand(true);

    let encrypt_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    encrypt_row.set_hexpand(true);

    let encrypt_label = gtk::Label::new(Some(pick(
        pt,
        "C_riptografar o sistema",
        "_Encrypt the system",
    )));
    encrypt_label.set_use_underline(true);
    encrypt_label.set_xalign(0.0);
    encrypt_label.set_hexpand(true);
    encrypt_label.set_wrap(true);

    let encrypt_switch = gtk::Switch::new();
    encrypt_switch.set_active(state.encrypt);
    encrypt_switch.set_valign(gtk::Align::Center);
    encrypt_label.set_mnemonic_widget(Some(&encrypt_switch));

    encrypt_row.append(&encrypt_label);
    encrypt_row.append(&encrypt_switch);

    let encrypt_desc = text_label(pick(
        pt,
        "Protege os dados do disco com LUKS1. Você precisará digitar a senha a cada inicialização.",
        "Protects disk data with LUKS1. You will need to enter the password at every boot.",
    ));

    let encrypt_info = Callout::info(
        pick(pt, "Senha do LUKS", "LUKS password"),
        pick(
            pt,
            "A criptografia usa a mesma senha da conta de usuário definida na etapa Conta e pede a senha a cada inicialização. Aplica-se à partição raiz e aos volumes dentro dela.",
            "Encryption uses the same password as the user account set in the Account step and asks for the password at every boot. It applies to the root partition and volumes inside it.",
        ),
    );

    let encrypt_warn = Callout::warn(
        pick(pt, "Sem chave de recuperação", "No recovery key"),
        pick(
            pt,
            "Se você esquecer a senha, os dados não poderão ser recuperados. Não há chave de recuperação.",
            "If you forget the password, the data cannot be recovered. There is no recovery key.",
        ),
    );
    encrypt_warn.set_visible(state.encrypt);

    encrypt_body.append(&encrypt_row);
    encrypt_body.append(&encrypt_desc);
    encrypt_body.append(&encrypt_info.widget());
    encrypt_body.append(&encrypt_warn.widget());

    let encrypt_card = titled_card(
        pick(pt, "Criptografia do disco (LUKS1)", "Disk encryption (LUKS1)"),
        None,
        &encrypt_body,
    );
    page.content().append(&encrypt_card);

    // -----------------------------------------------------------------
    // LVM
    // -----------------------------------------------------------------
    let lvm_body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    lvm_body.set_hexpand(true);

    let lvm_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    lvm_row.set_hexpand(true);

    let lvm_label = gtk::Label::new(Some(pick(pt, "_Usar LVM", "_Use LVM")));
    lvm_label.set_use_underline(true);
    lvm_label.set_xalign(0.0);
    lvm_label.set_hexpand(true);
    lvm_label.set_wrap(true);

    let lvm_switch = gtk::Switch::new();
    lvm_switch.set_active(state.lvm);
    lvm_switch.set_valign(gtk::Align::Center);
    lvm_label.set_mnemonic_widget(Some(&lvm_switch));

    lvm_row.append(&lvm_label);
    lvm_row.append(&lvm_switch);

    let lvm_desc = text_label(pick(
        pt,
        "Agrupa as partições do sistema em volumes lógicos.",
        "Groups system partitions into logical volumes.",
    ));
    let lvm_note = text_label(pick(
        pt,
        "Cria o volume físico (PV) na partição raiz, o grupo de volumes roseus e o volume lógico root. O LVM só se aplica à partição raiz.",
        "Creates the physical volume (PV) on the root partition, volume group roseus and logical volume root. LVM applies only to the root partition.",
    ));

    let lvm_combo = Callout::info(
        pick(pt, "LUKS com LVM", "LUKS with LVM"),
        pick(
            pt,
            "LUKS e LVM podem ser usados juntos: o LUKS protege a partição raiz e o LVM organiza o volume lógico root dentro dela.",
            "LUKS and LVM can be used together: LUKS protects the root partition and LVM organizes the root logical volume inside it.",
        ),
    );
    lvm_combo.set_visible(state.lvm && state.encrypt);

    lvm_body.append(&lvm_row);
    lvm_body.append(&lvm_desc);
    lvm_body.append(&lvm_note);
    lvm_body.append(&lvm_combo.widget());

    let lvm_card = titled_card("LVM", None, &lvm_body);
    page.content().append(&lvm_card);

    // -----------------------------------------------------------------
    // Swap
    // -----------------------------------------------------------------
    let swap_body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    swap_body.set_hexpand(true);

    let swap_label = gtk::Label::new(Some("S_wap"));
    swap_label.set_use_underline(true);
    swap_label.set_xalign(0.0);
    swap_label.set_hexpand(true);
    swap_label.set_wrap(true);

    let swap_labels = [
        pick(pt, "Sem swap", "No swap"),
        pick(pt, "Swap pequena (2 GiB)", "Small swap (2 GiB)"),
        pick(pt, "Swap para suspender", "Swap for suspend"),
        pick(pt, "Arquivo de swap", "Swap file"),
    ];
    let swap_dropdown = gtk::DropDown::from_strings(&swap_labels);
    swap_dropdown.set_hexpand(true);
    swap_dropdown.set_selected(swap_index(state.swap));
    swap_label.set_mnemonic_widget(Some(&swap_dropdown));

    let swap_desc = text_label(swap_description(pt, state.swap));
    let swap_note = text_label(pick(
        pt,
        "O tamanho do swap depende da memória e do espaço livre. Para suspender, o swap precisa ser maior ou igual à memória RAM.",
        "Swap size depends on memory and free space. To suspend, swap must be greater than or equal to RAM.",
    ));

    let btrfs_swap_callout = Callout::warn(
        pick(pt, "Arquivo de swap em Btrfs", "Swap file on Btrfs"),
        pick(
            pt,
            "O swap em arquivo não é suportado em Btrfs. O instalador ignora o arquivo de swap com um aviso e continua sem swap em arquivo.",
            "A swap file is not supported on Btrfs. The installer ignores the swap file with a warning and continues without a swap file.",
        ),
    );
    btrfs_swap_callout
        .set_visible(state.filesystem == Filesystem::Btrfs && state.swap == SwapKind::File);

    swap_body.append(&swap_label);
    swap_body.append(&swap_dropdown);
    swap_body.append(&swap_desc);
    swap_body.append(&swap_note);
    swap_body.append(&btrfs_swap_callout.widget());

    let swap_card = titled_card("Swap", None, &swap_body);
    page.content().append(&swap_card);

    // -----------------------------------------------------------------
    // Atualização imediata do estado e dos avisos
    // -----------------------------------------------------------------
    {
        let ctx_fs = ctx.clone();
        let fs_desc_c = fs_desc.clone();
        let btrfs_callout_c = btrfs_callout.clone();
        let swap_warn_c = btrfs_swap_callout.clone();
        let swap_dropdown_c = swap_dropdown.clone();
        fs_dropdown.connect_selected_notify(move |dropdown| {
            let filesystem = fs_from_index(dropdown.selected());
            let swap = swap_from_index(swap_dropdown_c.selected());
            ctx_fs.update(|s| s.filesystem = filesystem);
            fs_desc_c.set_text(fs_description(pt, filesystem));
            btrfs_callout_c.set_visible(filesystem == Filesystem::Btrfs);
            swap_warn_c.set_visible(filesystem == Filesystem::Btrfs && swap == SwapKind::File);
        });
    }

    {
        let ctx_swap = ctx.clone();
        let swap_desc_c = swap_desc.clone();
        let swap_warn_c = btrfs_swap_callout.clone();
        let fs_dropdown_c = fs_dropdown.clone();
        swap_dropdown.connect_selected_notify(move |dropdown| {
            let swap = swap_from_index(dropdown.selected());
            let filesystem = fs_from_index(fs_dropdown_c.selected());
            ctx_swap.update(|s| s.swap = swap);
            swap_desc_c.set_text(swap_description(pt, swap));
            swap_warn_c.set_visible(filesystem == Filesystem::Btrfs && swap == SwapKind::File);
        });
    }

    {
        let ctx_encrypt = ctx.clone();
        let encrypt_warn_c = encrypt_warn.clone();
        let lvm_combo_c = lvm_combo.clone();
        let lvm_switch_c = lvm_switch.clone();
        encrypt_switch.connect_state_set(move |_switch, active| {
            let lvm = lvm_switch_c.is_active();
            ctx_encrypt.update(|s| s.encrypt = active);
            encrypt_warn_c.set_visible(active);
            lvm_combo_c.set_visible(active && lvm);
            gtk::glib::Propagation::Proceed
        });
    }

    {
        let ctx_lvm = ctx.clone();
        let lvm_combo_c = lvm_combo.clone();
        let encrypt_switch_c = encrypt_switch.clone();
        lvm_switch.connect_state_set(move |_switch, active| {
            let encrypt = encrypt_switch_c.is_active();
            ctx_lvm.update(|s| s.lvm = active);
            lvm_combo_c.set_visible(active && encrypt);
            gtk::glib::Propagation::Proceed
        });
    }

    // -----------------------------------------------------------------
    // Navegação
    // -----------------------------------------------------------------
    let back = page.back_button();
    let ctx_back = ctx.clone();
    back.connect_clicked(move |_| {
        ctx_back.navigate(PageId::Disk);
    });

    let next = page.next_button();
    let ctx_next = ctx.clone();
    next.connect_clicked(move |_| {
        ctx_next.navigate(PageId::Account);
    });

    page.widget().upcast()
}
