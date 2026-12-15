# Roseus Linux 0.7.0 — Plano de otimização extrema (100 subagentes)

Status: plano original executado; a 0.7.0 foi publicada. O QEMU/CI foi concluído em docs/OTIMIZACAO-0.7.0-RESULTADOS.md; a auditoria posterior de 100 subagentes está em docs/evidencias/otimizacao-0.7.0/subagentes/RESUMO-100-SESSOES.md. Este documento é histórico: os critérios de boot abaixo não foram comprovados e há achados abertos para uma futura 0.7.1.
Data: 2026-12-14
Repositório: /home/linuxuser/Roseus-Linux (versão alvo: 0.7.0; base 0.6.0)
Estudo-base: /home/linuxuser/.Estudo Omarchy

## Decisões do usuário

1. Release alvo: 0.7.0.
2. 100 subagentes = 100 sessões ao longo de ondas (não simultâneos).
3. Mudanças invasivas permitidas.
4. Hardware: a máquina atual é a referência teórica, mas não tem Roseus instalado. Validação por virtualização (QEMU BIOS/UEFI, loop devices) e GitHub Actions; hardware real só se houver como instalar/bootar depois.
5. O plano deve ser persistido em docs/ para não perder contexto.

## Objetivo

Aplicar ao Roseus Linux 0.7.0 o método e os princípios do estudo Omarchy, com uma força-tarefa de 100 subagentes em 10 esquadrões de 10, produzindo o trabalho de otimização mais completo já feito no projeto: ganhos medidos em boot, sessão, memória, apps, imagem, build, instalador e manutenção, sem quebrar segurança, acessibilidade, i18n ou dados do usuário.

Tese central do estudo: desempenho vem de remover trabalho do caminho crítico, não de tuning de kernel. O Omarchy é Arch + Hyprland + Quickshell + Limine; o Roseus é Debian 13 (trixie) + Cinnamon + GTK4 + live-build. Transferir princípios, não copiar soluções específicas.

## Referências do estudo (lidas)

- analysis/OMARCHY_EXECUTIVE.md — resumo executivo, premissas, top 10 riscos.
- analysis/OMARCHY_LLM_DOSSIER.md — 145 entradas.
- analysis/OMARCHY_FINDINGS.jsonl — 463 achados.
- analysis/50_AGENT_TASKS.json e 50_AGENT_TASKS_SYNTH.json — metodologia de 50 agentes (recon, síntese, verificação, matriz, grafo).
- analysis/DOSSIE_DRAFT.md, 07_METHOD_DRAFT.md, 04_INDEX_CURATED.md.

Números/princípios que importam:
- initramfs zstd vs gzip: 12,4 s vs 17,9 s (-31%) no Omarchy.
- zram padrão min(RAM/2, 8 GiB), mas alerta: zram cheio não transborda (swapfile noauto) -> OOM. No Roseus precisa de fallback real.
- Boot crítico: eliminar esperas, serviços e trabalho desnecessário no initramfs/boot.
- Menu/UI: guards e cold start têm budgets no estudo; medir latência equivalente no Cinnamon.
- Update/instalador: evitar reescritas/esperas desnecessárias e operações sequenciais caras.
- O estudo não mede boot total, RSS total, FPS/frametime, watts nem temperatura -> o Roseus deve medir.

## Estrutura: 10 esquadrões × 10 agentes = 100 sessões

Cada esquadrão tem arquivos disjuntos. Quem implementa não verifica o próprio achado. Esquadrão 10 não implementa: mede, tenta refutar ganhos e faz o gate. Orquestrador (sessão principal) commita, integra e decide; subagentes não publicam APT.

| # | Esquadrão | Missão | Alvos principais |
|---|---|---|---|
| 1 | Boot, initramfs, kernel, GRUB | Caminho power-on -> login; compressão, módulos, firmware, cmdline, esperas | auto/config, overlay/bootloaders, etc/default/grub.d, hooks |
| 2 | Serviços, systemd, LightDM, sessão | Cortar daemons/timers/sockets inúteis, critical-chain, autostart | overlay/includes.chroot/etc/systemd, xdg/autostart, LightDM |
| 3 | Imagem e pipeline de build | Squashfs, listas/metapacotes, hooks, tamanho da ISO, tempo de build | auto/config, overlay/package-lists, scripts/, .github/workflows |
| 4 | Cinnamon, tema, ícones, fontes, X11 | Startup da sessão, efeitos, cache de ícones, latência do menu | overlay/includes.chroot/usr/share, etc/dconf, resources/theme, resources/icons |
| 5 | Apps Rust (welcome, calculator, monitor, disk) | Cold start, RSS, init preguiçoso, binários (LTO/strip), IO bloqueante | resources/{welcome,calculator,monitor,disk} |
| 6 | Instalador roseus-setup + engine | Startup da UI, cópia/descompressão, initramfs do alvo, etapas | resources/setup |
| 7 | Memória, disco e update | zram + swap de transbordo, swappiness, journald, dpkg/apt, Flatpak, fstrim | overlay/includes.chroot/etc, hooks, metapacotes |
| 8 | GPU, energia, térmica, firmware | Mesa/VA-API, NVIDIA híbrida, perfis de energia, suspensão, Wi-Fi, firmware; sem enfraquecer mitigações | etc, firmware, serviços de energia |
| 9 | Rede e daemons de fundo | NetworkManager/DNS, avahi, cups, bluetooth, atualizadores, telemetria, primeiro login | etc, autostart, pacotes |
| 10 | Medição, QA, segurança e regressão | Baseline, benchmarks reproduzíveis, revisão adversarial, matriz QEMU, docs | scripts/checks, Makefile, CI, docs/ |

Composição sugerida por esquadrão: 1 líder (mapeia estudo -> Roseus), 3 reconhecedores, 4 implementadores em áreas disjuntas, 2 verificadores independentes (também cuidam da evidência). Esquadrão 10: 10 verificadores especialistas.

## Ondas de execução (limite de concorrência)

Restrições operacionais:
- Máquina: 4 núcleos, 3,6 GiB RAM, /tmp (tmpfs) 91% cheio. Não rodar builds pesados/ISO localmente; usar GitHub Actions. Evitar worktrees/artefatos em tmpfs.
- Concorrência recomendada: no máximo 8–10 subagentes ativos por vez para respeitar taxa, evitar conflitos e não saturar o shell local.
- Workers: DeepSeek V4.1 Flash (opencode-go/deepseek-v4.1-flash), conforme AGENTS.md; explore/#low para busca, general/#high para implementação, general/#max para revisão/julgamento. Tarefas pequenas com retorno em JSON Schema.
- Um arquivo tem um único dono por onda; se dois precisarem do mesmo arquivo, um implementa e o outro revisa, ou retornam diff para o orquestrador aplicar.
- Toda mudança é conferida por execução: make verify, make release-check, cargo test/check, checks de scripts; resposta de subagente não é evidência.

### Fase 0 — Baseline e tradução do estudo (sem alterar produto)
1. Onda 0A: 10 agentes (1 por esquadrão) mapeiam achados Omarchy -> oportunidades Roseus com arquivo:linha, impacto, risco e esforço.
2. Onda 0B: esquadrão 10 constrói/executa harness de medição:
   - boot BIOS e UEFI em QEMU (tempo total; systemd-analyze, critical-chain, blame);
   - RAM idle após login e após 60 s;
   - cold start e RSS dos apps Rust (welcome, calculator, monitor, disk);
   - latência de abertura do menu Cinnamon e troca de tema (se viável);
   - tamanho da ISO, tempo de build no CI, tempo de instalação em loop/QEMU;
   - lista de serviços/pacotes e uso de disco.
3. Gate 0: relatório de baseline + matriz impacto x risco x esforço; usuário aprova prioridades.

### Fase 1 — Ganhos seguros e mensuráveis
Corte de serviços e autostart, compressão initramfs/squashfs, cache de ícones/fontes, perfil release Rust, ajustes de build. Reversível e acima do ruído de medição.

### Fase 2 — Mudanças estruturais
Caminho crítico boot/sessão, zram com fallback, dieta de pacotes/metapacotes, startup dos apps e instalador, cache DNS/rede, energia/GPU. Mudanças invasivas permitidas, mas cada uma com medição, rollback e revisão de segurança.

### Fase 3 — Prova e entrega
- Segunda medição em QEMU BIOS/UEFI e loop devices; comparação com baseline.
- make verify; make release-check; cargo test/check nos apps; checks aplicáveis.
- Segurança: Secure Boot, LUKS, firewall, mitigações de CPU, permissões intactos.
- Acessibilidade e i18n intactos; sem perda de dados em instalador/update.
- Documentação: docs/ do plano, CHANGELOG.md, ROADMAP.md, evidências.
- Só versão 0.7.0 quando tudo provado; o que não provar ganho é revertido. Publicação APT é manual (não feita por subagente).

## Critérios de aceite (a fixar com baseline)

Toda proposta precisa declarar: métrica, valor antes, valor depois, método de medição, ruído, risco, rollback. Sem número, não entra. Metas direcionais (ajustar após baseline):
- reduzir tempo de boot útil em QEMU e tempo de systemd userspace;
- reduzir RAM idle e RSS dos apps;
- reduzir tamanho da ISO e/ou tempo de build;
- reduzir tempo/custo do instalador sem perder segurança;
- manter ou melhorar startup da sessão Cinnamon;
- zero regressão em verify/release-check/testes/cargo.

## Linhas vermelhas

- Não desligar mitigações de CPU, Secure Boot, LUKS, firewall ou permissões mínimas.
- Não quebrar acessibilidade, i18n (pt_BR/en_US e demais), teclado ABNT2, Cinnamon.
- Não remover funcionalidade só para ganhar milissegundo; trade-offs precisam ser explícitos e aprovados.
- Não copiar cegamente soluções Arch/Hyprland/Quickshell/Limine/systemd-boot/snapshots BTRFS.
- Não publicar APT nem fazer release fora do fluxo/CI; não commitar por subagente.
- Não rodar build de ISO localmente na máquina de 3,6 GiB.

## Entregáveis

1. docs/relatorio-otimizacao-0.7.0.md (ou nome equivalente) com plano, metodologia, achados, medições antes/depois, decisões e rollbacks.
2. Harness de benchmark versionado em scripts/ (reproduzível em CI/QEMU).
3. Commits pequenos e revertíveis, agrupados por esquadrão/área.
4. Atualizações em CHANGELOG.md, ROADMAP.md e docs/ relevante.
5. Evidências de QEMU/CI e logs de verificação.

## Primeiro passo após sair do modo plano

1. Copiar este plano para docs/OTIMIZACAO-0.7.0.md e criar branch/versão de trabalho. (feito)
2. Disparar Fase 0 (onda de 10 agentes) + esquadrão 10 para harness/baseline.
3. Apresentar Gate 0 ao usuário antes de qualquer alteração de produto.
