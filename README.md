<div align="center">

# Poly-Vortex

Bot HFT/Low-Latency em Rust para operacoes automatizadas na Polymarket, com foco inicial no mercado BTC Up/Down 5m.

O Poly-Vortex coleta dados publicos da Binance e da Polymarket, calcula metricas pos-beat, analisa divergencia entre o movimento real do BTC e a reacao probabilistica da Polymarket, e evolui de forma controlada ate uma futura camada de execucao real.

Estado atual: `PUBLIC_READ_ONLY`. Nenhuma ordem real, private key, CLOB privado, cancelamento real ou `LIVE_TRADING` esta liberado.

![Rust](https://img.shields.io/badge/Rust-1.95%2B-orange?logo=rust)
![Cargo](https://img.shields.io/badge/Cargo-workspace-blue?logo=rust)
![Polymarket](https://img.shields.io/badge/Polymarket-public%20data-black)
![Binance](https://img.shields.io/badge/Binance-BTCUSDT-yellow)
![Mode](https://img.shields.io/badge/mode-PUBLIC_READ_ONLY-green)
![Status](https://img.shields.io/badge/status-em%20desenvolvimento-blue)
![Live Trading](https://img.shields.io/badge/LIVE_TRADING-bloqueado-red)
![Real Orders](https://img.shields.io/badge/ordens%20reais-bloqueadas-red)
![License](https://img.shields.io/badge/license-privado-lightgrey)

</div>

## Aviso de seguranca

Poly-Vortex esta em desenvolvimento e opera, no estado atual, em `PUBLIC_READ_ONLY`.

- Sem ordem real.
- Sem cancelamento real.
- Sem private key.
- Sem credenciais.
- Sem `LIVE_TRADING`.
- Sem recomendacao financeira.

Este projeto observa dados publicos e prepara validacao humana. Ele nao deve ser interpretado como sistema pronto para operar capital real.

## Visao geral

Poly-Vortex e um workspace Rust cujo objetivo final e operar de forma automatizada, controlada e low-latency na Polymarket, com foco inicial nos mercados BTC Up/Down 5m.

A Binance e tratada como referencia externa do movimento real do BTC. A Polymarket e tratada como mercado alvo, com precos probabilisticos proprios, spread, liquidez, ruido e possivel atraso de reprecificacao.

A fase atual permanece PUBLIC_READ_ONLY: coleta publica, cockpit, TUI, web local, validacao visual e preparacao futura de Recorder/Analyzer. Nenhuma operacao real esta liberada.

O sistema busca estudar oportunidades dentro da propria janela BTC Up/Down 5m, com compra e venda futura dentro do mesmo mercado, nao apenas esperar a resolucao final. Hoje essa hipotese ainda e analisada de forma bloqueada e observacional, sem sinal operacional real.

## Estrategia conceitual

| Conceito | Papel atual |
| --- | --- |
| Beat 4:58 | Marco de referencia capturado no mercado ativo quando o tempo regressivo esta em torno de 4:58. |
| Delta Binance pos-beat | Movimento do BTCUSDT desde o beat. |
| Reacao Polymarket Up/Down | Mudanca dos mids probabilisticos dos outcomes desde o beat. |
| Divergencia observacional | Comparacao comportamental entre movimento Binance e reacao Polymarket. Nao e sinal. |
| OFI publico | Metrica observacional derivada de top book/depth publico quando ha dados suficientes. |
| CVD | Permanece bloqueado se nao houver fonte publica confiavel de trade flow. |
| Validacao visual | Comparacao humana por TUI e web local. |
| Recorder/Analyzer futuros | Trilha futura para registrar dados publicos e analisar padroes offline. |

A operacao futura estudada pelo projeto nao e apenas comprar e esperar a resolucao final do mercado. A hipotese futura e observar possiveis entradas e saidas dentro da propria janela, quando houver reprecificacao, estabilizacao, reversao, perda de forca, piora de spread, perda de liquidez ou risco temporal. Essa camada ainda nao existe.

## Arquitetura

O projeto e organizado como Rust Workspace.

| Crate | Responsabilidade |
| --- | --- |
| `vortex-core` | Ingestao, normalizacao, cockpit PUBLIC_READ_ONLY, TUI e web local. Nao decide e nao executa ordens. |
| `vortex-bot` | Orquestracao futura de instancia de bot, quando autorizada. |
| `vortex-shared` | Tipos, contratos e utilitarios compartilhados. |
| `decision-engine` | Calculos e decisoes futuras, ainda bloqueadas para sinal operacional real. |
| `execution-engine` | Caminho futuro de execucao, assinatura e envio quando autorizado. Atualmente bloqueado para uso real. |
| `risk-engine` | Limites, circuit breakers e bloqueios de seguranca. |

## Modos atuais

Snapshot unico:

```powershell
cargo run -p vortex-core --bin cockpit_public_read_only
```

Watch beat:

```powershell
cargo run -p vortex-core --bin cockpit_public_read_only -- --watch-beat
```

TUI/terminal:

```powershell
cargo run -p vortex-core --bin cockpit_public_read_only -- --visual
```

Web local:

```powershell
cargo run -p vortex-core --bin cockpit_public_read_only -- --web --web-timeout-seconds=0
```

## Web local

URL local:

```txt
http://127.0.0.1:8787
```

Endpoint consumido pela tela:

```txt
GET /api/snapshot
```

A tela web local nao chama Binance nem Polymarket diretamente. Ela consome apenas o snapshot PUBLIC_READ_ONLY produzido pelo backend local do cockpit.

Links auxiliares na tela podem abrir:

- Polymarket oficial do slug atual.
- Binance BTCUSDT oficial.

Esses links existem apenas para comparacao humana lado a lado.

## Seguranca e bloqueios

| Bloqueio | Status |
| --- | --- |
| `AUTH-BLOCKER-001` | Ativo |
| `BLOCKER-001` | Ativo |
| CLOB privado | Bloqueado |
| `/data/orders` | Bloqueado |
| CLOB `/trades` autenticado | Bloqueado |
| User Channel autenticado | Bloqueado |
| Private key | Bloqueada |
| CLOB L2 real | Bloqueado |
| Ordem real | Bloqueada |
| Cancelamento real | Bloqueado |
| Relayer submit | Bloqueado |
| `LIVE_TRADING` | Bloqueado |

Flags esperadas:

```txt
PUBLIC_READ_ONLY=true
is_tradable=false
can_send_orders=false
can_cancel_orders=false
signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY
```

## Status das fases

| Fase | Status |
| --- | --- |
| Fases estruturais e cockpit PUBLIC_READ_ONLY | Concluidas conforme checklist |
| Fase 30.1 - Validacao visual humana inicial por TUI/terminal | Evidencia parcial registrada |
| Fase 30.2 - Frontend web local PUBLIC_READ_ONLY | Concluida |
| Fase 30.3 - Validacao web humana oficial por multiplas janelas | Pendente |
| Fase 31 - Recorder Historico PUBLIC_READ_ONLY | Pendente |
| Fase 32 - Analyzer Offline de Padroes | Pendente |
| Fase 33 - Intencao Observacional Multicriterio | Pendente |
| Fase 34 - Regras Observacionais de Saida | Pendente |
| Fase 35 - Relatorio de Efetividade das Intencoes | Pendente |

## Como validar localmente

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Esses comandos nao devem exigir credenciais, conta real, private key ou acesso operacional privado.

## Estrutura de pastas resumida

```txt
crates/
docs/
polymarket_oficial_v2/
target/
*.md
```

Documentos raiz prioritarios:

- `REGRAS_PROJETO.md`
- `BLUEPRINT.md`
- `CHECKLIST.md`
- `CHANGELOG.md`
- `POLYMARKET_INTEGRATION_GUIDE.md`
- `POLYMARKET_SOURCE_MAP.md`

## Roadmap

1. Validar visualmente a web local por multiplas janelas BTC Up/Down 5m.
2. Criar Recorder Historico PUBLIC_READ_ONLY.
3. Criar Analyzer Offline de Padroes.
4. Criar Intencao Observacional Multicriterio PUBLIC_READ_ONLY.
5. Validar hipoteses historicas antes de qualquer discussao sobre paper/private/live.

Private key, CLOB privado, ordem real, cancelamento real e `LIVE_TRADING` continuam fora do escopo atual.

## Licenca e uso

Projeto privado da Aksurim Software.

- Nao publicar segredos.
- Nao commitar `.env`.
- Nao adicionar credenciais ao repositorio.
- Nao transformar observacao em recomendacao financeira.

## Autor

Aksurim Software  
Joannderson Lucena
