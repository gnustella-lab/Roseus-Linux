# Segurança do instalador Roseus

Resumo curto para quem lê o pacote ou revisa o código. O documento normativo
completo é `docs/setup/SECURITY.md`; o contrato de implementação é
`docs/setup/CONTRACT.md`.

## Garantias principais

- **Sem root implícito.** A UI roda sem privilégio. `pkexec` só é chamado no
  clique de instalar, depois da confirmação; `--probe` e `--version` não pedem
  autenticação e não alteram disco.
- **pkexec + stdio, sem daemon.** `/usr/bin/pkexec` executa
  `/usr/libexec/roseus-setup-engine --stdio` com argv fixo, sem shell. Não há
  serviço D-Bus persistente nem zbus; o processo root vive só durante a
  instalação.
- **Plano e senhas pelo stdin.** A primeira linha do pipe é o JSON `Start`
  (plano + senhas). Senhas nunca vão para argv, ambiente, arquivo temporário,
  log ou mensagens de UI; `chpasswd` e `cryptsetup` as recebem por pipe.
- **Motor não confia na UI.** Protocolo e `plan.validate()` são revalidados no
  motor root, com validação adicional de caminhos, dispositivos e strings.
- **Re-probe e hash antes da fase destrutiva.** A identidade do disco (caminho,
  tamanho, modelo, serial/sysfs) é conferida por novo probe no início e
  imediatamente antes da fase destrutiva, com proteção TOCTOU por descritor e
  `O_NOFOLLOW`. O hash determinístico do plano (`confirmation_hash()`) é
  exibido na UI e registrado pelo motor antes do commit.
- **Sem shell e sem `/tmp`.** Todo comando usa `Command` com caminho absoluto
  e argumentos em vetor; `sh -c`/`bash -c` são proibidos. Segredos ficam em
  pipes/memória; não há arquivo temporário previsível em `/tmp`.
- **Montagens confinadas.** Destinos de montagem ficam somente em `/target` ou
  subdiretórios controlados, sem traversal e sem seguir symlink; escritas no
  target usam `O_NOFOLLOW`/verificação de componentes.
- **Log seguro.** `/var/log/roseus-setup.log` é root `0600`, aberto com
  `O_NOFOLLOW`, com redação de senhas/segredos e sanitização de linhas antes de
  ir para o log ou para a UI.
- **Cancelamento seguro.** `Cancel` só é efetivo antes do commit destrutivo;
  depois, a UI desabilita o botão e o motor não é interrompido no meio de
  `mkfs`/`cryptsetup`.
- **Limpeza em erro.** Montagens em `/target`, swap, LUKS e LVM criados pelo
  motor são desfeitos em ordem, sem tocar em montagens/LUKS pré-existentes; erro
  após o commit não tenta reverter dados apagados.
- **Remoção de pacotes conservadora.** O módulo de pacotes remove no chroot
  `/target` somente a allowlist fixa de pacotes de live/instalador, sem
  `autoremove`, sem globs e sem rede obrigatória.

## Referências

- Modelo de ameaças, regras detalhadas, casos de teste de abuso (AT-01..AT-21) e
  checklist de revisão T5-06: `docs/setup/SECURITY.md`.
- Decisões congeladas, tipos do plano e protocolo NDJSON: `docs/setup/CONTRACT.md`.
- Secure Boot no sistema instalado: `docs/SECURE-BOOT.md`.
