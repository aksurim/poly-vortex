# POLYMARKET SOURCE MAP - POLY-VORTEX

## STATUS
- Data/Hora: 2026-04-30 11:29:51 -03:00
- Fase: FASE 1 - VALIDACAO DA DOCUMENTACAO OFICIAL POLYMARKET
- Escopo: inventario, validacao documental e mapa de fontes oficiais.
- Codigo de aplicacao: nao criado.
- Integracao funcional: nao criada.
- Resultado geral: BLOQUEADO PARA IMPLEMENTACAO DE LIVE_TRADING, ORDENS REAIS E ORDENS ABERTAS DEPENDENTES DE HEARTBEAT ate resolver BLOCKER-001.

---

## INVENTARIO OFICIAL LOCAL
- Raiz validada: `polymarket_oficial/`
- Pasta oficial de documentacao: `polymarket_oficial/Documentation/`
- Pasta oficial de API Reference: `polymarket_oficial/API Reference/`
- Arquivos Markdown oficiais lidos: 164
- Erros de leitura: 0
- Cobertura critica encontrada:
  - Markets
  - Orderbook
  - Orders
  - Authentication
  - WebSocket
  - Fees
  - Tick size
  - Positions
  - Trades
  - Rate limits
  - Error codes
  - Matching engine restarts
  - Relayer/gasless transactions

---

## REGRAS DE PRECEDENCIA DOCUMENTAL
- BLUEPRINT.md prevalece em conflito de arquitetura do projeto.
- Documentacao oficial local em `polymarket_oficial/Documentation/` e `polymarket_oficial/API Reference/` prevalece sobre resumos locais.
- `POLYMARKET_INTEGRATION_GUIDE.md` continua como guia interpretativo Aksurim.
- Arquivos `01_*.md` a `09_*.md` sao auxiliares locais e nao substituem fonte oficial.

---

## MAPA DE FONTES POR CONTRATO CRITICO

### 1. Autenticacao CLOB
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/API Reference/Overview/Authentication.md`
  - `polymarket_oficial/Documentation/Trading/Quickstart.md`
- Contrato validado:
  - Public/read endpoints de Gamma, Data API e CLOB read nao exigem autenticacao.
  - Endpoints de trading CLOB exigem L2 headers.
  - L1 usa private key e EIP-712 para criar/derivar credenciais e assinar ordens.
  - L2 usa `apiKey`, `secret`, `passphrase` com HMAC-SHA256.
  - Headers L2 obrigatorios para trading:
    - `POLY_ADDRESS`
    - `POLY_SIGNATURE`
    - `POLY_TIMESTAMP`
    - `POLY_API_KEY`
    - `POLY_PASSPHRASE`
  - Ordem criada ainda exige assinatura do payload mesmo com L2.
  - Signature types:
    - `0` EOA
    - `1` POLY_PROXY
    - `2` GNOSIS_SAFE
- Implicacao para o projeto:
  - Nunca logar private key, API secret, passphrase ou assinatura.
  - Chaves devem ser isoladas por bot.
  - LIVE_TRADING deve permanecer bloqueado por flags ate autorizacao formal.

### 2. Criacao de ordens
- Status: VALIDADO COM BLOQUEIO PARCIAL EM HEARTBEAT
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Create Order.md`
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Overview.md`
  - `polymarket_oficial/Documentation/Core Concepts/Order Lifecycle.md`
  - `polymarket_oficial/API Reference/Orders/Post a new order.md`
- Contrato validado:
  - Todas as ordens sao expressas como limit orders.
  - Tipos oficiais: `GTC`, `GTD`, `FOK`, `FAK`.
  - Post-only e permitido apenas com `GTC` e `GTD`.
  - Post-only deve ser rejeitado se cruzar o book.
  - Ordem deve conter campos obrigatorios como maker, signer, taker, tokenId, makerAmount, takerAmount, side, expiration, nonce, feeRateBps, signature, salt e signatureType.
  - Respostas de `POST /order` podem incluir status `live`, `matched`, `delayed`.
  - Documentacao narrativa tambem cita `unmatched`; tratar como status possivel ate contrato final ser confirmado em implementacao.
  - Erros oficiais incluem tick size invalido, tamanho minimo invalido, duplicidade, saldo/allowance insuficiente, expiracao invalida, post-only invalido, FOK nao preenchido, erro de execucao e mercado nao pronto.
- Implicacao para o projeto:
  - Maker post-only deve usar somente `GTC` ou `GTD`.
  - Nunca assumir sucesso de envio.
  - Validar por API depois de qualquer resposta.
  - `unmatched` deve ser tratado defensivamente como estado nao final ate validacao posterior.

### 3. Cancelamento de ordens
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Cancel Order.md`
  - `polymarket_oficial/API Reference/Orders/Cancel single order.md`
  - `polymarket_oficial/API Reference/Orders/Cancel multiple orders.md`
  - `polymarket_oficial/API Reference/Orders/Cancel all orders.md`
  - `polymarket_oficial/API Reference/Orders/Cancel orders for a market.md`
- Contrato validado:
  - Cancelamentos exigem L2 authentication.
  - Cancelamento unitario usa `DELETE /order`.
  - Cancelamento multiplo usa `DELETE /orders`.
  - Cancelamento total usa `DELETE /cancel-all`.
  - Cancelamento por mercado usa `DELETE /cancel-market-orders`.
  - Resposta contem `canceled` e `not_canceled`.
  - Cancel single funciona mesmo em cancel-only mode.
  - Cancelamento onchain existe como fallback, mas exige transacao.
- Implicacao para o projeto:
  - Cancelamento deve ser best-effort e seguido de reconsulta de ordens abertas.
  - `not_canceled` nunca pode ser ignorado.

### 4. Consulta de ordens e fills parciais
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/API Reference/Orders/Get single order by ID.md`
  - `polymarket_oficial/API Reference/Orders/Get user orders.md`
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Overview.md`
- Contrato validado:
  - Consulta de ordem por ID usa `GET /order/{orderID}`.
  - Consulta de ordens abertas usa `GET /orders`.
  - Campos oficiais incluem `id`, `status`, `market`, `asset_id`, `side`, `original_size`, `size_matched`, `price`, `outcome`, `order_type`, `maker_address`, `owner`, `expiration`, `associate_trades`, `created_at`.
  - Status de ordem na API Reference inclui `ORDER_STATUS_LIVE`, `ORDER_STATUS_INVALID`, `ORDER_STATUS_CANCELED_MARKET_RESOLVED`, `ORDER_STATUS_CANCELED`, `ORDER_STATUS_MATCHED`.
  - `size_matched` e `associate_trades` permitem reconciliar fills parciais.
- Implicacao para o projeto:
  - Fill real deve ser derivado de `size_matched`, trades associados e consulta de trades.
  - Estado local nunca e fonte unica de verdade.

### 5. Trades
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/API Reference/Trades/Get trades.md`
  - `polymarket_oficial/API Reference/Profile/Get trades for a user or markets.md`
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Overview.md`
  - `polymarket_oficial/Documentation/Core Concepts/Order Lifecycle.md`
- Contrato validado:
  - CLOB `GET /trades` exige readonly ou L2 API key.
  - Data API `GET /trades` permite consultar trades por usuario/mercado.
  - Status de trade incluem matched/mined/confirmed/retrying/failed em variantes de nomenclatura.
  - Trade pode conter `maker_orders`, `transaction_hash`, `bucket_index`, `match_time`, `last_update`, `fee_rate_bps`.
- Implicacao para o projeto:
  - `CONFIRMED` deve ser tratado como terminal de sucesso.
  - `FAILED` deve ser tratado como terminal de falha.
  - `MATCHED`, `MINED`, `RETRYING` nao devem ser considerados finais.

### 6. WebSocket Market Channel
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Trading/WebSocket/WebSocket Overview.md`
  - `polymarket_oficial/Documentation/Trading/WebSocket/WebSocket Market Channel.md`
  - `polymarket_oficial/API Reference/WebSocket/Market Channel.md`
- Contrato validado:
  - Endpoint: `wss://ws-subscriptions-clob.polymarket.com/ws/market`
  - Canal publico, sem autenticacao.
  - Subscricao usa `assets_ids` e `type: market`.
  - Eventos oficiais: `book`, `price_change`, `tick_size_change`, `last_trade_price`, `best_bid_ask`, `new_market`, `market_resolved`.
  - `best_bid_ask`, `new_market` e `market_resolved` exigem `custom_feature_enabled: true`.
  - Heartbeat WS: cliente envia `PING` a cada 10s e servidor responde `PONG`.
- Implicacao para o projeto:
  - WS market pode alimentar sinal, mas nao pode ser fonte unica de verdade.
  - Evento `tick_size_change` deve invalidar tick size em memoria imediatamente.
  - Eventos atrasados/duplicados devem ser tratados defensivamente.

### 7. WebSocket User Channel
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Trading/WebSocket/WebSocket Overview.md`
  - `polymarket_oficial/Documentation/Trading/WebSocket/WebSocket User Channel.md`
  - `polymarket_oficial/API Reference/WebSocket/User Channel.md`
- Contrato validado:
  - Endpoint: `wss://ws-subscriptions-clob.polymarket.com/ws/user`
  - Canal autenticado.
  - Subscricao usa `auth` com `apiKey`, `secret`, `passphrase`, `type: user`, e opcionalmente `markets` por condition IDs.
  - Eventos oficiais: `order` e `trade`.
  - `order.type` inclui `PLACEMENT`, `UPDATE`, `CANCELLATION`.
  - Trade status inclui `MATCHED`, `MINED`, `CONFIRMED`, `RETRYING`, `FAILED`.
  - Heartbeat WS: cliente envia `PING` a cada 10s e servidor responde `PONG`.
- Implicacao para o projeto:
  - User channel deve ser usado para reconciliacao rapida, mas nao substitui consulta API.
  - Credenciais do user channel nunca podem ser expostas em cliente ou logs.

### 8. Markets e eventos
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Core Concepts/Markets & Events.md`
  - `polymarket_oficial/Documentation/Market Data/Fetching Markets.md`
  - `polymarket_oficial/API Reference/Markets/List markets.md`
  - `polymarket_oficial/API Reference/Markets/Get market by id.md`
  - `polymarket_oficial/API Reference/Markets/Get market by slug.md`
  - `polymarket_oficial/API Reference/Events/List events.md`
  - `polymarket_oficial/API Reference/Events/Get event by slug.md`
- Contrato validado:
  - Market e unidade negociavel.
  - Condition ID identifica mercado nos contratos.
  - Token IDs representam outcomes negociaveis no CLOB.
  - Mercado so deve ser tratado como negociavel via CLOB quando `enableOrderBook` for verdadeiro.
  - Busca por slug, tags e eventos ativos/nao fechados esta documentada.
- Implicacao para o projeto:
  - Bot deve validar mercado aberto/ativo e token IDs antes de qualquer dry-run de ordem.
  - Slug/evento nao substitui token ID para orderbook/ordem.

### 9. Orderbook e pricing
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Core Concepts/Prices & Orderbook.md`
  - `polymarket_oficial/Documentation/Trading/Orderbook.md`
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get order book.md`
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get market price.md`
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get midpoint price.md`
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get spread.md`
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get last trade price.md`
- Contrato validado:
  - Orderbook CLOB e publico e nao exige autenticacao.
  - `GET /book` usa `token_id`.
  - Resposta inclui `market`, `asset_id`, `timestamp`, `hash`, `bids`, `asks`, `min_order_size`, `tick_size`, `neg_risk`, `last_trade_price`.
  - Bids sao ordenados por maior preco; asks por menor preco.
  - `hash` pode detectar mudanca no estado do orderbook.
  - Batch endpoints existem para books, prices, midpoints e spreads.
- Implicacao para o projeto:
  - Pre-validacao de ordem deve usar orderbook atual, tick size, min_order_size e neg_risk.
  - Hash/timestamp devem ser capturados para auditoria de decisao.

### 10. Tick size
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Overview.md`
  - `polymarket_oficial/Documentation/Trading/Orderbook.md`
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get tick size.md`
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get tick size by path parameter.md`
  - `polymarket_oficial/Documentation/Trading/WebSocket/WebSocket Market Channel.md`
- Contrato validado:
  - Tick sizes documentados incluem `0.1`, `0.01`, `0.001`, `0.0001`.
  - Ordem fora do tick size e rejeitada.
  - `GET /tick-size` e `GET /tick-size/{token_id}` retornam `minimum_tick_size`.
  - WebSocket market emite `tick_size_change`.
- Implicacao para o projeto:
  - Tick size nao pode ser hardcoded.
  - Mudanca de tick size deve bloquear ou recalcular ordem pendente/dry-run.

### 11. Fees
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Trading/Fees.md`
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get fee rate.md`
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get fee rate by path parameter.md`
- Contrato validado:
  - Maioria dos mercados nao tem fee.
  - Alguns mercados tem taker fee.
  - `GET /fee-rate` retorna `base_fee`.
  - `feeRateBps` faz parte do payload assinado da ordem.
  - Fee deve ser buscada dinamicamente, nao hardcoded.
- Implicacao para o projeto:
  - Dry-run deve buscar fee antes de assinar.
  - Alteracao/ausencia de fee deve bloquear ordem real.

### 12. Rate limits
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/API Reference/Overview/Rate Limits.md`
  - `polymarket_oficial/Documentation/Resources/Error Codes.md`
- Contrato validado:
  - Cloudflare aplica throttling.
  - CLOB general: 9.000 req/10s.
  - CLOB market data: `/book`, `/price`, `/midpoint` 1.500 req/10s; batch variants com limites menores.
  - Trading endpoints tem burst e sustained limits.
  - `POST /order`: 3.500 req/10s e 36.000 req/10min.
  - `DELETE /order`: 3.000 req/10s e 30.000 req/10min.
  - Relayer `/submit`: 25 req/min.
  - 429 exige backoff exponencial.
- Implicacao para o projeto:
  - Limites internos do bot devem ser muito mais conservadores que limites oficiais.
  - 429 nunca deve gerar retry agressivo.

### 13. Error handling
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Resources/Error Codes.md`
  - `polymarket_oficial/Documentation/Trading/Matching Engine Restarts.md`
  - `polymarket_oficial/API Reference/Orders/Post a new order.md`
  - `polymarket_oficial/API Reference/Orders/Cancel single order.md`
- Contrato validado:
  - Erros CLOB retornam JSON com campo `error`.
  - 400: payload/parametros/regra de negocio invalida.
  - 401: autenticacao invalida.
  - 404: entidade nao encontrada.
  - 425: matching engine reiniciando.
  - 429: rate limit.
  - 500: erro interno.
  - 503: exchange pausada ou cancel-only.
  - Matching engine reinicia semanalmente as tercas 7:00 AM ET, tipicamente cerca de 90s, e pode retornar 425.
- Implicacao para o projeto:
  - 425, 429 e 500 podem ser recuperaveis com backoff limitado, conforme contexto.
  - 400 de payload/regra de negocio nao deve ser repetido sem mudanca.
  - 503 deve pausar executor; cancel-only permite cancelamentos quando documentado.

### 14. Positions
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Core Concepts/Positions & Tokens.md`
  - `polymarket_oficial/API Reference/Profile/Get current positions for a user.md`
  - `polymarket_oficial/API Reference/Profile/Get positions for a market.md`
  - `polymarket_oficial/API Reference/Profile/Get closed positions for a user.md`
- Contrato validado:
  - Posicao e saldo de outcome tokens.
  - Data API `GET /positions` exige `user`.
  - Filtros incluem market, eventId, sizeThreshold, redeemable, mergeable, limit, offset, sortBy e sortDirection.
  - Campos incluem proxyWallet, asset, conditionId, size, avgPrice, currentValue, PnL, curPrice, outcome e negativeRisk.
- Implicacao para o projeto:
  - Posicao real deve ser validada fora do estado local.
  - PnL e exposicao nao devem depender apenas dos eventos WebSocket.

### 15. Server time e time sync
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/API Reference/Orderbook & Pricing/Get server time.md`
  - `polymarket_oficial/API Reference/Overview/Authentication.md`
- Contrato validado:
  - CLOB `GET /time` retorna Unix timestamp do servidor.
  - Autenticacao usa timestamps em headers.
- Implicao para o projeto:
  - Deve existir validacao de drift contra NTP e/ou server time antes de operar.
  - Timestamp incorreto pode invalidar autenticacao.

### 16. Relayer / gasless transactions
- Status: VALIDADO COM ESCOPO RESTRITO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Trading/Gasless Transactions.md`
  - `polymarket_oficial/API Reference/Relayer/Submit a transaction.md`
  - `polymarket_oficial/API Reference/Relayer/Get relayer address and nonce.md`
  - `polymarket_oficial/Documentation/Resources/Contract Addresses.md`
- Contrato validado:
  - Relayer executa transacoes gasless para wallet deployment, approvals, CTF operations e transfers.
  - Relayer `/submit` exige Builder API Key ou Relayer API Key.
  - Estados de transacao: `STATE_NEW`, `STATE_EXECUTED`, `STATE_MINED`, `STATE_CONFIRMED`, `STATE_FAILED`, `STATE_INVALID`.
  - Relayer nao substitui o contrato CLOB de `POST /order` para criacao de ordens no mapa atual.
- Implicacao para o projeto:
  - Para ordens CLOB, fonte primaria e `POST /order`.
  - Para approvals, split/merge/redeem e wallet operations, fonte primaria e Relayer/gasless.
  - Uso do termo "Relay" no BLUEPRINT deve ser tratado como camada de execucao externa, mas a implementacao de ordem deve seguir contrato CLOB ate instrucao/documento oficial adicional.

### 17. Contratos onchain e enderecos
- Status: VALIDADO
- Fontes oficiais:
  - `polymarket_oficial/Documentation/Resources/Contract Addresses.md`
  - `polymarket_oficial/Documentation/Core Concepts/Positions & Tokens.md`
- Contrato validado:
  - Polygon mainnet, chain id 137.
  - USDC.e: `0x2791Bca1f2de4661ED88A30C99A7a9449Aa84174`.
  - CTF Exchange: `0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E`.
  - Neg Risk CTF Exchange: `0xC5d563A36AE78145C45a50134d48A1215220f80a`.
  - Conditional Tokens CTF: `0x4D97DCd97eC945f40cF65F87097ACe5EA0476045`.
- Implicacao para o projeto:
  - Enderecos nao devem ser inventados.
  - Para Rust SDK, preferir configuracao oficial embutida quando disponivel.

---

## BLOQUEIOS E LACUNAS

### BLOCKER-001 - Heartbeat CLOB divergente entre documentacao narrativa e OpenAPI
- Severidade: CRITICA
- Area: seguranca operacional de ordens abertas.
- Decisao de arquitetura:
  - Heartbeat e obrigatorio para seguranca de ordens abertas.
  - Nao assumir que `heartbeat_id` existe no contrato real.
  - Nao implementar `HeartbeatService` definitivo nesta fase.
  - Manter LIVE_TRADING, ordens reais e ordens abertas dependentes de heartbeat bloqueadas.
- Fontes envolvidas:
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Overview.md`
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Create Order.md`
  - `polymarket_oficial/API Reference/Orders/Send heartbeat.md`
- Divergencia:
  - Documentacao narrativa informa que heartbeat deve manter `heartbeat_id`, usar valor vazio no primeiro envio, atualizar o ID retornado, e que falha em heartbeat pode cancelar ordens abertas em janela aproximada de 10s + buffer.
  - API Reference de `POST /heartbeats` documenta resposta simples `{ "status": "ok" }` e nao mostra request body, `heartbeat_id`, nem schema de erro com ID correto.
- Impacto:
  - Nao e seguro implementar heartbeat operacional definitivo sem confirmacao adicional.
  - Como heartbeat afeta seguranca e cancelamento automatico de ordens abertas, LIVE_TRADING e qualquer estrategia com ordens reais abertas devem permanecer bloqueados.
- Acao obrigatoria:
  - Antes da implementacao de heartbeat definitivo ou operacao real, obter confirmacao por fonte oficial, SDK oficial ou teste autorizado.
  - Ate la, tratar heartbeat como contrato BLOQUEADO.
- Modelo futuro permitido apenas como desenho, nao implementado nesta fase:
  - `HeartbeatMode::Stateless`: usa `POST /heartbeats` e espera `{ "status": "ok" }`.
  - `HeartbeatMode::StatefulWithId`: usa `heartbeat_id` somente se confirmado por fonte oficial, SDK ou teste autorizado.
  - Qualquer implementacao futura deve iniciar em modo seguro e sem ordens reais ate validacao.

### OBS-001 - Status `unmatched` aparece em documentacao narrativa, mas nao no enum OpenAPI de `POST /order`
- Severidade: MEDIA
- Area: normalizacao de status de ordem.
- Fontes envolvidas:
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Overview.md`
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Create Order.md`
  - `polymarket_oficial/API Reference/Orders/Post a new order.md`
- Divergencia:
  - Documentacao narrativa cita `unmatched`.
  - API Reference de response enum lista `live`, `matched`, `delayed`.
- Impacto:
  - Parser deve aceitar status desconhecido ou `unmatched` defensivamente.
  - Nao bloqueia Fase 2 porque nao impede inventario nem arquitetura, mas bloqueia parser estrito de status ate ser tratado.
- Acao obrigatoria:
  - Quando houver implementacao, nao usar enum fechado sem fallback.

### OBS-002 - User Channel AsyncAPI nao lista `FAK` em `order_type`, mas ordens oficiais suportam `FAK`
- Severidade: BAIXA para o escopo atual
- Area: WebSocket user order events.
- Fontes envolvidas:
  - `polymarket_oficial/API Reference/WebSocket/User Channel.md`
  - `polymarket_oficial/Documentation/Trading/Orders/Orders Overview.md`
- Divergencia:
  - User Channel order event enum lista `GTC`, `GTD`, `FOK`.
  - Ordem oficial suporta `FAK`.
- Impacto:
  - Escopo atual prioriza Maker Post-Only, que usa `GTC`/`GTD`; portanto nao bloqueia o proximo passo.
  - Parser futuro deve aceitar tipo desconhecido.
- Acao obrigatoria:
  - Nao assumir enum fechado para `order_type` em eventos WS.

---

## DECISOES DOCUMENTAIS PARA IMPLEMENTACOES FUTURAS
- Nenhuma ordem real pode ser enviada sem:
  - Documentacao oficial validada.
  - Read-only aprovado.
  - Dry-run aprovado.
  - `ENABLE_LIVE_TRADING=true`.
  - `ENABLE_REAL_ORDERS=true`.
  - Autorizacao formal registrada no checklist e changelog.
- WebSocket nunca sera fonte unica de verdade.
- Toda ordem deve ser revalidada por API apos envio.
- Tick size e fee rate devem ser buscados dinamicamente.
- Rate limit interno deve ser conservador e inferior ao limite oficial.
- Matching engine restart HTTP 425 deve ser tratado com backoff e estado seguro.
- Heartbeat CLOB permanece bloqueado ate resolucao do BLOCKER-001.
- LIVE_TRADING, ordens reais e ordens abertas dependentes de heartbeat permanecem bloqueadas enquanto BLOCKER-001 estiver ativo.

---

## STATUS FINAL DA FASE 1
- Inventario oficial: CONCLUIDO.
- Autenticacao: VALIDADA.
- Ordens: VALIDADA COM BLOCKER-001 EM HEARTBEAT.
- WebSocket: VALIDADO.
- Tick size, fees e rate limits: VALIDADO.
- Mapa de fontes: CONCLUIDO.
- Proxima fase: BLOQUEADA para qualquer caminho que envolva LIVE_TRADING, ordens reais ou ordens abertas dependentes de heartbeat ate decisao sobre BLOCKER-001.
