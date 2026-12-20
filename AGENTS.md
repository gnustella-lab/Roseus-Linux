# Roseus-Linux — orquestração de subagents

## Papéis

- **Orquestrador:** a sessão principal (Muse Ember). Planeja, divide tarefas,
  dispara os subagents, verifica os resultados e entrega o resumo ao usuário.
  Só ela commita, publica e toma decisões irreversíveis.
- **Workers:** subagents **DeepSeek V4.1 Flash** — opencode-go/deepseek-v4.1-flash.
  O usuário autorizou disparo direto, sem confirmar a cada tarefa.

## Como despachar

| Tarefa | agent | Variante |
|---|---|---|
| Explorar, buscar, triar, resumir | explore | #low |
| Implementar código/scripts, corrigir | general | #high |
| Revisão difícil, julgamento entre propostas | general | #max |
| Classificar/extrair/deduplicar texto já lido | llm() sem tools | padrão low |

Regras:

1. Um subagent por arquivo/área; tarefa pequena e com retorno definido (use JSON Schema).
2. Paralelo só com arquivos disjuntos. Se dois workers tocariam o mesmo arquivo,
   um implementa e o outro só revisa — ou ambos retornam diff e o orquestrador aplica.
3. Padrão fan-out depois verificação: quem achou não é quem confirma. Um segundo
   worker (ou o orquestrador) tenta refutar o achado antes de ele valer.
4. Todo resultado é conferido por execução antes de ser dado como pronto:
   'make verify', 'cargo test'/'cargo check' nos apps Rust, conforme a área tocada.
   Resposta de subagent sozinha não é evidência.
5. Workflow inteiro (scout, workers, verificação, arquivos finais) numa única
   chamada execute; ao principal volta só o resumo, não o bruto.
6. O repositório APT é publicado e reassinado pelo workflow apt-publish
   (cron semanal + tags v*), com a chave no environment apt-publish. Subagent
   nenhum roda scripts/repo-publish.sh com a chave real nem mexe no secret.

## Contexto do projeto

- Distro Debian 13 (trixie) amd64, Cinnamon, live-build. Versão em VERSION.
- Estrutura: auto/config (live-build), overlay/ (listas, tema, .debs locais),
  resources/ (welcome Rust/GTK4, metapacotes), scripts/ (build, verify, checks/),
  docker/Dockerfile, apt/ (repo assinado).
- Apps Rust próprios: calculator, welcome, monitor/disk — preferir Rust onde há
  escolha (ver README.md e docs/RUST-MIGRATION.md).
- Alvos úteis: 'make verify', 'make release-check' (não publica nada),
  'make metapackages', 'make calculator', 'make welcome', 'make test' (QEMU).
