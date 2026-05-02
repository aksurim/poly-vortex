# 00 — SUMÁRIO DE ORIENTAÇÃO DA DOCUMENTAÇÃO POLYMARKET GLOBAL V2

## 1. Finalidade deste documento

Este arquivo serve como guia de navegação e orientação para a pasta `polymarket_oficial_v2/`.

Ele deve ser arquivado dentro da raiz da pasta:

```txt
polymarket_oficial_v2/00_SUMARIO_ORIENTACAO_POLYMARKET_V2.md
```

Objetivo:
- Ajudar o Agent da IDE a localizar rapidamente os documentos corretos.
- Separar documentação de referência geral, API Reference, Trading, WebSocket, Orders, Migration e pUSD.
- Evitar uso de documentação antiga ou fontes fora do escopo.
- Garantir que o Poly-Vortex seja revalidado com base na documentação Global V2.

---

## 2. Escopo oficial

### Dentro do escopo

```txt
polymarket_oficial_v2/
```

Fonte original:

```txt
https://docs.polymarket.com/
```

Escopo:
- Polymarket Global
- CLOB V2
- pUSD
- Exchange V2
- API Reference Global
- Trading Global
- WebSocket Global

### Fora do escopo

```txt
https://docs.polymarket.us/
```

A documentação Polymarket US não deve ser usada no Poly-Vortex.

---

## 3. Regra de precedência documental

Para qualquer decisão técnica sobre Polymarket, seguir esta ordem:

1. `Migrating to CLOB V2/Migrating to CLOB V2.md`
2. `API Reference/`
3. `Documentation/Trading/`
4. `Documentation/Core Concepts/`
5. `Documentation/Resources/`
6. `POLYMARKET_SOURCE_MAP.md` atualizado no projeto
7. Resumos auxiliares locais, apenas como navegação

Se houver conflito entre documentação antiga e esta pasta V2, a documentação V2 prevalece.

Se houver conflito entre documentação oficial e interpretação anterior do projeto, registrar bloqueio e solicitar decisão humana.

---

## 4. Estrutura geral da pasta

A pasta possui 161 arquivos Markdown distribuídos principalmente em:

```txt
polymarket_oficial_v2/
├── API Reference/
├── Documentation/
└── Migrating to CLOB V2/
```

---

## 5. Documento mais importante para revalidação V2

### Caminho

```txt
Migrating to CLOB V2/Migrating to CLOB V2.md
```

### Uso no Poly-Vortex

Este é o documento central da migração.

Ele deve ser lido antes de qualquer ajuste em:
- criação de ordem;
- assinatura de ordem;
- campos de ordem;
- contratos;
- collateral;
- fees;
- SDK/client;
- endpoints produtivos;
- compatibilidade V1/V2.

### Pontos críticos identificados

- CLOB V2 está ativo desde 28/04/2026.
- SDKs e ordens assinadas V1 não funcionam mais em produção.
- Produção usa `https://clob.polymarket.com`.
- O host antigo de teste `https://clob-v2.polymarket.com` não é alvo produtivo.
- Colateral mudou de USDC.e para pUSD.
- Order struct mudou.
- `nonce`, `feeRateBps` e `taker` foram removidos da ordem assinada.
- `timestamp`, `metadata` e `builder` foram adicionados.
- Domínio EIP-712 do Exchange mudou para versão `2`.
- Fees agora são definidas/calculadas no match, não embutidas na ordem assinada.

---

## 6. Principais áreas para o Poly-Vortex

## 6.1 Autenticação

### Documentos principais

```txt
API Reference/Overview/Authentication.md
Documentation/Trading/Quickstart.md
Documentation/Trading/Overview.md
Documentation/Trading/Client Reference/L1 Methods.md
Documentation/Trading/Client Reference/L2 Methods.md
```

### Uso

Consultar para:
- L1 authentication;
- L2 authentication;
- API credentials;
- headers `POLY_*`;
- assinatura EIP-712;
- signature types;
- proxy wallet;
- funder address.

### Atenção V2

A autenticação L1/L2 da API continua conceitualmente semelhante, mas a assinatura da ordem mudou no CLOB V2.

---

## 6.2 Criação e envio de ordens

### Documentos principais

```txt
Documentation/Trading/Orders/Create Order.md
Documentation/Trading/Orders/Overview.md
Documentation/Core Concepts/Order Lifecycle.md
API Reference/Orders/POST Post a new order.md
API Reference/Orders/POST Post multiple orders.md
```

### Uso

Consultar para:
- formato de ordem;
- tipos de ordem;
- status possíveis;
- campos obrigatórios;
- criação/postagem;
- respostas da API;
- comportamento de lifecycle.

### Atenção V2

A assinatura V2 remove campos antigos da ordem assinada e adiciona novos campos.

O Agent não deve reutilizar estruturas V1 sem revalidação.

---

## 6.3 Cancelamento de ordens

### Documentos principais

```txt
Documentation/Trading/Orders/Cancel Order.md
API Reference/Orders/DEL Cancel single order.md
API Reference/Orders/DEL Cancel multiple orders.md
API Reference/Orders/DEL Cancel all orders.md
API Reference/Orders/DEL Cancel orders for a market.md
```

### Uso

Consultar para:
- cancelamento unitário;
- cancelamento múltiplo;
- cancelamento total;
- cancelamento por mercado;
- resposta com ordens canceladas/não canceladas.

### Regra Aksurim

Cancelamento é sempre best-effort e deve ser seguido de reconsulta/reconciliação.

---

## 6.4 Heartbeat

### Documento principal

```txt
API Reference/Orders/POST Send heartbeat.md
```

### Uso

Consultar para:
- contrato atual do endpoint de heartbeat;
- requisitos de autenticação;
- resposta documentada;
- relação com ordens abertas.

### Atenção

O projeto já possui `BLOCKER-001` sobre divergência de heartbeat entre documentação narrativa e referência formal anterior.

Com a documentação V2, o Agent deve revalidar esse bloqueio, mas não deve removê-lo sem prova documental clara.

---

## 6.5 Orderbook e pricing

### Documentos principais

```txt
Documentation/Core Concepts/Prices & Orderbook.md
Documentation/Trading/Orderbook.md
API Reference/Orderbook & Pricing/GET Get order book.md
API Reference/Orderbook & Pricing/POST Get order books (request body).md
API Reference/Orderbook & Pricing/GET Get market price.md
API Reference/Orderbook & Pricing/GET Get midpoint price.md
API Reference/Orderbook & Pricing/GET Get spread.md
API Reference/Orderbook & Pricing/GET Get last trade price.md
API Reference/Orderbook & Pricing/GET Get server time.md
```

### Uso

Consultar para:
- leitura pública de book;
- preço;
- midpoint;
- spread;
- last trade;
- server time;
- batch books.

### Fase relacionada

Fase 11 do checklist: validação read-only de conectividade pública.

---

## 6.6 Tick size e fees

### Documentos principais

```txt
Documentation/Trading/Fees.md
API Reference/Orderbook & Pricing/GET Get fee rate.md
API Reference/Orderbook & Pricing/GET Get fee rate by path parameter.md
API Reference/Orderbook & Pricing/GET Get tick size.md
API Reference/Orderbook & Pricing/GET Get tick size by path parameter.md
Documentation/Trading/WebSocket/Market Channel.md
```

### Uso

Consultar para:
- tick size;
- fee rate;
- fee dinâmica;
- validação econômica da ordem;
- eventos de mudança de tick size.

### Atenção V2

Fees não devem mais ser tratadas como campo assinado da ordem V2.

---

## 6.7 pUSD e collateral

### Documentos principais

```txt
Documentation/Core Concepts/Polymarket USD.md
Migrating to CLOB V2/Migrating to CLOB V2.md
Documentation/Resources/Contracts.md
Documentation/Trading/Bridge/Deposit.md
Documentation/Trading/Bridge/Withdraw .md
Documentation/Trading/Bridge/Quote.md
Documentation/Trading/Bridge/Supported Assets.md
API Reference/Bridge/GET Get supported assets.md
API Reference/Bridge/POST Get a quote.md
API Reference/Bridge/POST Create deposit addresses.md
API Reference/Bridge/POST Create withdrawal addresses.md
API Reference/Bridge/GET Get transaction status.md
```

### Uso

Consultar para:
- pUSD;
- migração USDC.e → pUSD;
- saldo/collateral;
- depósitos;
- saques;
- bridge.

### Atenção para o Poly-Vortex

Qualquer lógica anterior que assuma USDC.e como collateral deve ser revalidada.

---

## 6.8 WebSocket

### Documentos principais

```txt
Documentation/Trading/WebSocket/Overview.md
Documentation/Trading/WebSocket/Market Channel.md
Documentation/Trading/WebSocket/User Channel.md
Documentation/Trading/WebSocket/Real-Time Data Socket.md
API Reference/WebSocket/WSS Market Channel.md
API Reference/WebSocket/WSS User Channel.md
API Reference/WebSocket/WSS Sports Channel.md
```

### Uso

Consultar para:
- market channel;
- user channel;
- eventos de book;
- eventos de ordem/trade;
- ping/pong;
- reconexão;
- autenticação WS User.

### Regra Aksurim

WebSocket nunca é fonte única de verdade.
Sempre reconciliar com API/estado local quando houver ação crítica.

---

## 6.9 Markets, Events e Token IDs

### Documentos principais

```txt
Documentation/Core Concepts/Markets & Events.md
Documentation/Market Data/Fetching Markets.md
API Reference/Markets/GET List markets.md
API Reference/Markets/GET List markets (keyset pagination).md
API Reference/Markets/GET Get market by id.md
API Reference/Markets/GET Get market by slug.md
API Reference/Markets/GET Get market by token.md
API Reference/Events/GET List events.md
API Reference/Events/GET List events (keyset pagination).md
API Reference/Events/GET Get event by slug.md
API Reference/Events/GET Get event by id.md
```

### Uso

Consultar para:
- descobrir mercado BTC Up/Down 5min;
- buscar mercado por slug;
- obter token IDs;
- validar se mercado está ativo/aberto;
- relacionar evento, condition ID e outcomes.

---

## 6.10 Positions, trades e reconciliação

### Documentos principais

```txt
Documentation/Core Concepts/Positions and Tokens.md
Documentation/Trading/CTF Tokens/Conditional Token Framework.md
API Reference/Profile/GET Get current positions for a user.md
API Reference/Profile/GET Get closed positions for a user.md
API Reference/Profile/GET Get positions for a market.md
API Reference/Profile/GET Get trades for a user or markets.md
API Reference/Trades/GET Get trades.md
API Reference/Trades/GET Get builder trades.md
```

### Uso

Consultar para:
- posições atuais;
- posições fechadas;
- trades;
- reconciliação;
- fills;
- estado real da conta.

---

## 6.11 Rate limits e erros

### Documentos principais

```txt
API Reference/Overview/Rate Limits.md
Documentation/Resources/Error Codes.md
```

### Uso

Consultar para:
- limites por endpoint;
- erro 429;
- backoff;
- classificação de erro recuperável/não recuperável.

---

## 6.12 Contratos e endereços

### Documento principal

```txt
Documentation/Resources/Contracts.md
```

### Uso

Consultar para:
- Exchange V2;
- Neg Risk Adapter/Exchange;
- pUSD/collateral;
- contratos auxiliares;
- verifyingContract EIP-712.

### Atenção

Não hardcodar contrato antigo V1.

---

## 6.13 Relayer e gasless

### Documentos principais

```txt
Documentation/Trading/Gasless Transactions.md
API Reference/Relayer/GET Check if a safe is deployed.md
API Reference/Relayer/GET Get current nonce for a user.md
API Reference/Relayer/GET Get relayer address and nonce.md
API Reference/Relayer/POST Submit a transaction.md
```

### Uso

Consultar para:
- proxy wallet;
- gasless relayer;
- Safe;
- transações via relayer;
- nonce de relayer.

---

## 6.14 Client Reference e SDKs

### Documentos principais

```txt
API Reference/Overview/Clients & SDKs.md
Documentation/Trading/Client Reference/Public Methods.md
Documentation/Trading/Client Reference/L1 Methods.md
Documentation/Trading/Client Reference/L2 Methods.md
Documentation/Trading/Client Reference/Builder Methods.md
```

### Uso

Consultar para:
- equivalência SDK ↔ REST;
- métodos públicos;
- métodos L1;
- métodos L2;
- builder code;
- exemplos TS/Python/Rust.

### Atenção

O Poly-Vortex é em Rust. Usar exemplos Rust como apoio, mas não copiar arquitetura cegamente. O APS e o Blueprint do projeto prevalecem.

---

## 7. Impactos diretos no Poly-Vortex

A documentação V2 exige revalidação antes de avançar com qualquer integração Polymarket real.

Impactos principais:

1. `POLYMARKET_SOURCE_MAP.md` atual deve ser atualizado para V2.
2. Contratos antigos V1 devem ser marcados como obsoletos ou suspeitos.
3. Criação/assinatura de ordens deve usar estrutura V2.
4. Fees não devem ser tratadas como `feeRateBps` assinado na ordem V2.
5. Collateral deve considerar pUSD.
6. Endereço de contrato/verifyingContract deve vir de `Documentation/Resources/Contracts.md`.
7. `BLOCKER-001` de heartbeat deve ser reavaliado com a documentação V2.
8. Deve ser criado `BLOCKER-002 — Polymarket CLOB V2 Migration` até a revalidação terminar.
9. Fase 11 não deve ser autorizada antes da revalidação documental V2, se o objetivo for evitar leituras baseadas em contrato antigo.

---

## 8. Recomendação de uso pelo Agent

Antes de executar qualquer fase dependente da Polymarket, o Agent deve:

1. Ler este sumário.
2. Ler `Migrating to CLOB V2/Migrating to CLOB V2.md`.
3. Ler `API Reference/Overview/Authentication.md`.
4. Ler os documentos da funcionalidade específica que será implementada.
5. Atualizar `POLYMARKET_SOURCE_MAP.md`.
6. Atualizar `CHECKLIST.md`.
7. Atualizar `CHANGELOG.md`.
8. Não escrever código de integração antes de fechar a revalidação documental.

---

## 9. Estado recomendado antes de continuar o Poly-Vortex

Até a revalidação V2 ser concluída:

- `LIVE_TRADING` permanece bloqueado.
- Ordens reais permanecem bloqueadas.
- Ordens abertas dependentes de heartbeat permanecem bloqueadas.
- Integração funcional Polymarket deve aguardar saneamento documental.
- Read-only público pode ser tecnicamente seguro, mas deve ser autorizado somente após decidir se a Fase 11 usará exclusivamente contratos V2.

---

## 10. Regra final

Esta pasta `polymarket_oficial_v2/` substitui a base documental anterior para qualquer assunto relacionado à Polymarket Global após o upgrade CLOB V2.

Nenhum comportamento antigo deve ser reaproveitado sem revalidação contra esta documentação.
