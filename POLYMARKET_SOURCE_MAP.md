# POLYMARKET SOURCE MAP - POLY-VORTEX

## STATUS
- Data/Hora: 2026-05-01 21:19:39 -03:00
- Fase: FASE 11 - READ-ONLY PUBLICO VALIDADO E CLOB PRIVADO BLOQUEADO
- Escopo: inventario V1 historico, saneamento CLOB V2 e mapa de impactos documentais.
- Codigo de aplicacao: nao criado.
- Integracao funcional: nao criada.
- Fonte ativa Polymarket Global: `polymarket_oficial_v2/`.
- Fonte historica/comparativa: `polymarket_oficial_LEGACY_V1_NAO_USAR_COMO_FONTE_ATIVA/`.
- Fora de escopo: `docs.polymarket.us`.
- Resultado geral: BLOQUEADO PARA IMPLEMENTACAO DE LIVE_TRADING, ORDENS REAIS, ORDENS ABERTAS DEPENDENTES DE HEARTBEAT, USER CHANNEL AUTENTICADO, DRY-RUN DEPENDENTE DE CONTA REAL E CLOB PRIVADO REAL ate resolver `BLOCKER-001`, `AUTH-BLOCKER-001` e receber autorizacao explicita de fase. `BLOCKER-002` foi resolvido documentalmente para leitura publica V2.

---

## INVENTARIO OFICIAL LOCAL
- Raiz V1 historica validada anteriormente: `polymarket_oficial_LEGACY_V1_NAO_USAR_COMO_FONTE_ATIVA/`
- Raiz V2 ativa validada: `polymarket_oficial_v2/`
- Pasta oficial V2 de documentacao: `polymarket_oficial_v2/Documentation/`
- Pasta oficial V2 de API Reference: `polymarket_oficial_v2/API Reference/`
- Pasta oficial V2 de migracao: `polymarket_oficial_v2/Migrating to CLOB V2/`
- Arquivos Markdown oficiais V2 lidos: 162
- Erros de leitura V2: 0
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
- `polymarket_oficial_v2/` prevalece para qualquer decisao Polymarket Global apos a migracao CLOB V2.
- `Migrating to CLOB V2/Migrating to CLOB V2.md` prevalece para diferencas V1/V2.
- Documentacao oficial local em `polymarket_oficial_v2/Documentation/` e `polymarket_oficial_v2/API Reference/` prevalece sobre resumos locais.
- `docs.polymarket.us` esta fora do escopo do Poly-Vortex.
- `polymarket_oficial_LEGACY_V1_NAO_USAR_COMO_FONTE_ATIVA/` e apenas referencia historica/comparativa e nao pode fundamentar nova implementacao sem validacao explicita contra V2.
- `POLYMARKET_INTEGRATION_GUIDE.md` continua como guia interpretativo Aksurim.
- Arquivos `01_*.md` a `09_*.md` sao auxiliares locais e nao substituem fonte oficial.

---

## SANEAMENTO DOCUMENTAL V2 - POLYMARKET GLOBAL

### Confirmacoes de escopo
- `polymarket_oficial_v2/` foi lida e passa a ser a fonte ativa da integracao Polymarket Global.
- `docs.polymarket.us` esta fora do escopo e nao deve ser usado no Poly-Vortex.
- CLOB V2 esta ativo desde 28/04/2026.
- SDKs V1 e ordens assinadas no formato V1 nao sao suportados em producao CLOB V2.
- A Fase 11 fica bloqueada ate autorizacao explicita posterior; `BLOCKER-002` sera decidido pela matriz de revalidacao V2 abaixo.

### Fontes V2 principais
- `polymarket_oficial_v2/00_SUMARIO_ORIENTACAO_POLYMARKET_V2.md`
- `polymarket_oficial_v2/Migrating to CLOB V2/Migrating to CLOB V2.md`
- `polymarket_oficial_v2/API Reference/Overview/Authentication.md`
- `polymarket_oficial_v2/API Reference/Overview/Clients & SDKs.md`
- `polymarket_oficial_v2/Documentation/Resources/Contracts.md`
- `polymarket_oficial_v2/Documentation/Core Concepts/Polymarket USD.md`
- `polymarket_oficial_v2/Documentation/Trading/Orders/Create Order.md`
- `polymarket_oficial_v2/API Reference/Orders/POST Post a new order.md`
- `polymarket_oficial_v2/API Reference/Orders/POST Send heartbeat.md`
- `polymarket_oficial_v2/Documentation/Trading/Fees.md`
- `polymarket_oficial_v2/API Reference/Orderbook & Pricing/GET Get CLOB market info.md`
- `polymarket_oficial_v2/Documentation/Trading/WebSocket/Market Channel.md`
- `polymarket_oficial_v2/Documentation/Trading/WebSocket/User Channel.md`

### Impactos V2 por contrato
- Endpoint de producao: CLOB V2 usa `https://clob.polymarket.com`; `https://clob-v2.polymarket.com` era host de teste pre-cutover e nao e alvo produtivo.
- SDK/client: V2 usa `@polymarket/clob-client-v2`, `py-clob-client-v2` e documentacao de Rust SDK V2; `@polymarket/clob-client` e `py-clob-client` V1 ficam obsoletos para producao.
- Autenticacao L1/L2: API auth permanece conceitualmente igual; L1 usa `ClobAuthDomain` versao `"1"` e L2 usa os 5 headers `POLY_*`. A assinatura de ordem, porem, mudou.
- EIP-712 domain: o dominio da Exchange para assinatura de ordem mudou para version `"2"`; o dominio de autenticacao L1 nao mudou.
- `verifyingContract`: Exchange V2 `0xE111180000d2663C0091e4f400237545B87B996B`; Neg Risk CTF Exchange V2 `0xe2222d279d744050d28e00520010520000310F59`.
- Order struct: assinatura V2 remove `taker`, `expiration`, `nonce` e `feeRateBps`; adiciona `timestamp`, `metadata` e `builder`. `expiration` continua no body `POST /order` para GTD, mas nao faz parte da struct EIP-712 assinada.
- Criacao de ordens: `POST /order` continua endpoint de criacao, mas payload V2 exige `timestamp`, `metadata`, `builder`, `salt`, `signatureType`, `signature`; `feeRateBps`, `nonce` e `taker` V1 nao devem ser reaproveitados. `post_only` permanece valido apenas para GTC/GTD e deve ser revalidado em dry-run futuro.
- Cancelamento: endpoints `DELETE /order`, `/orders`, `/cancel-all` e `/cancel-market-orders` continuam exigindo L2 auth e resposta com `canceled`/`not_canceled`; todo cancelamento permanece best-effort seguido de reconsulta/reconciliacao.
- Heartbeat: documentacao narrativa V2 ainda descreve `heartbeat_id`, janela de 10s + buffer e cancelamento automatico de ordens abertas; API Reference V2 de `POST /heartbeats` documenta resposta formal apenas `{status: ok}`. `BLOCKER-001` permanece ativo.
- Fees: fees sao definidas/calculadas no match time; makers nao pagam fees; `feeRateBps` nao deve ser campo assinado da ordem V2. Fee details devem ser obtidos via `getClobMarketInfo(conditionID)` quando aplicavel.
- Tick size: continua necessario validar tick size por token/mercado; V2 introduz `getClobMarketInfo()` como fonte agregada para `mts` e demais parametros CLOB.
- pUSD/collateral: collateral mudou de USDC.e para pUSD (`0xC011a7E12a19f7B1f670d46F03B03f3342E82DFB`), ERC-20 em Polygon com 6 decimais. API-only traders devem considerar wrapping USDC.e -> pUSD via CollateralOnramp.
- Balances/allowances: BUY exige saldo/allowance pUSD suficiente; SELL exige allowance de conditional tokens; CLOB rate limits V2 citam `GET balance allowance` e `UPDATE balance allowance`, mas contratos de leitura/escrita ainda exigem revalidacao especifica antes de qualquer implementacao.
- Orderbook/pricing: endpoints read-only permanecem publicos em `https://clob.polymarket.com`; `/book` usa `token_id`, retorna market, asset_id, timestamp, hash, bids, asks, min_order_size, tick_size, neg_risk e last_trade_price. `/clob-markets/{condition_id}` agrega tokens, tick size, min order size, fee details e RFQ status.
- WebSocket Market/User: URLs permanecem `wss://ws-subscriptions-clob.polymarket.com/ws/market` e `/ws/user`; payloads principais permanecem em grande parte iguais; `last_trade_price.fee_rate_bps` reflete fee efetivamente cobrada no trade; WS continua sendo sinal/reconciliacao rapida, nunca fonte unica de verdade.
- Positions/trades/reconciliacao: trades mantem estados `MATCHED`, `MINED`, `CONFIRMED`, `RETRYING`, `FAILED`; `bucket_index` e `match_time` podem ser necessarios para reconciliar trade logico em multiplas transacoes. Posicoes devem ser revalidadas contra Data API/Profile V2.
- Rate limits/errors: CLOB V2 em `https://clob.polymarket.com` mantem limites por grupos; `GET balance allowance` 200 req/10s, `UPDATE balance allowance` 50 req/10s, market data e trading com limites especificos. 425, 429, 500 e 503 continuam exigindo backoff/estado seguro.
- Relayer/gasless: relayer V2 usa `https://relayer-v2.polymarket.com`, Relayer API Key, `RELAYER_API_KEY` e `RELAYER_API_KEY_ADDRESS`; cobre deploy wallet, approvals de pUSD/outcome tokens, CTF operations e transfers. Builder HMAC antigo nao assina ordens V2, mas pode continuar relacionado ao relayer.
- Contracts: V2 contracts em Polygon chain id 137 devem substituir enderecos Exchange V1; CTF Exchange V2, Neg Risk CTF Exchange V2, pUSD, CollateralOnramp/Offramp e adapters devem vir de `Documentation/Resources/Contracts.md`.

### Contratos V1 obsoletos ou pendentes de revalidacao
- Obsoleto para producao: SDKs V1 (`@polymarket/clob-client`, `py-clob-client`) e qualquer estrutura de ordem assinada V1.
- Obsoleto para assinatura V2: `nonce`, `feeRateBps`, `taker` e `expiration` dentro da struct EIP-712 assinada.
- Obsoleto para collateral operacional: assumir USDC.e como collateral direto de trading.
- Obsoleto para Exchange/verifyingContract: enderecos V1 `0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E` e `0xC5d563A36AE78145C45a50134d48A1215220f80a` como destino de assinatura V2.
- Precisa de revalidacao: contratos Rust existentes em `polymarket_market_data`, `polymarket_market_ws` e `polymarket_user_ws`, pois foram criados com base V1 e podem estar parcialmente compativeis mas nao devem ser tratados como fonte aprovada para Fase 11.
- Precisa de revalidacao: heartbeat e semantica de `heartbeat_id` por divergencia narrativa/API Reference V2.
- Precisa de revalidacao: balances/allowances e approvals pUSD/outcome tokens antes de qualquer read-only privado, dry-run ou ordem.

## MATRIZ ATIVA DE REVALIDACAO V2

### 1. Endpoint de producao
- Status: VALIDADO V2.
- Fonte oficial: `polymarket_oficial_v2/Migrating to CLOB V2/Migrating to CLOB V2.md`.
- Decisao: usar `https://clob.polymarket.com` para CLOB Global. `https://clob-v2.polymarket.com` era host de teste pre-cutover.
- Impacto: qualquer configuracao antiga ou host V1/pre-cutover precisa de ajuste antes de uso operacional.

### 2. SDK/client
- Status: VALIDADO V2.
- Fontes oficiais: `polymarket_oficial_v2/API Reference/Overview/Clients & SDKs.md`; `polymarket_oficial_v2/Migrating to CLOB V2/Migrating to CLOB V2.md`.
- Decisao: V2 usa `@polymarket/clob-client-v2`, `py-clob-client-v2` e SDK Rust V2 quando aplicavel.
- Impacto: SDKs V1 estao obsoletos para producao.

### 3. Autenticacao L1/L2
- Status: VALIDADO V2.
- Fonte oficial: `polymarket_oficial_v2/API Reference/Overview/Authentication.md`.
- Decisao: auth L1/L2 permanece conceitualmente igual; L1 usa `ClobAuthDomain` version `"1"` e L2 usa headers `POLY_ADDRESS`, `POLY_SIGNATURE`, `POLY_TIMESTAMP`, `POLY_API_KEY`, `POLY_PASSPHRASE`.
- Impacto: nao criar nem usar credenciais reais nesta fase; assinatura de ordem V2 e contrato separado.

### 4. EIP-712 domain e verifyingContract
- Status: VALIDADO V2.
- Fontes oficiais: `polymarket_oficial_v2/Migrating to CLOB V2/Migrating to CLOB V2.md`; `polymarket_oficial_v2/Documentation/Resources/Contracts.md`.
- Decisao: assinatura de ordem usa Exchange domain version `"2"`; Exchange V2 `0xE111180000d2663C0091e4f400237545B87B996B`; Neg Risk Exchange V2 `0xe2222d279d744050d28e00520010520000310F59`.
- Impacto: Exchange/verifyingContract V1 fica obsoleto para assinatura de ordem V2.

### 5. Order struct e criacao de ordens
- Status: VALIDADO V2 COM BLOQUEIO OPERACIONAL.
- Fontes oficiais: `polymarket_oficial_v2/Documentation/Trading/Orders/Create Order.md`; `polymarket_oficial_v2/API Reference/Orders/POST Post a new order.md`.
- Decisao: struct assinada V2 remove `taker`, `expiration`, `nonce` e `feeRateBps`; adiciona `timestamp`, `metadata` e `builder`. `expiration` permanece apenas no body `POST /order` para GTD.
- Impacto: contratos V1 de ordem devem ser substituidos em fase futura autorizada. Nenhuma assinatura, dry-run ou ordem real foi criada.

### 6. Cancelamento
- Status: VALIDADO V2 COM BLOQUEIO OPERACIONAL.
- Fontes oficiais: `polymarket_oficial_v2/Documentation/Trading/Orders/Cancel Order.md`; `polymarket_oficial_v2/API Reference/Orders/DEL Cancel single order.md`; `polymarket_oficial_v2/API Reference/Orders/DEL Cancel multiple orders.md`; `polymarket_oficial_v2/API Reference/Orders/DEL Cancel all orders.md`; `polymarket_oficial_v2/API Reference/Orders/DEL Cancel orders for a market.md`.
- Decisao: cancelamentos exigem L2 auth e devem ser tratados como best-effort com reconsulta/reconciliacao.
- Impacto: sem credenciais reais e sem chamadas mutaveis nesta etapa.

### 7. Heartbeat
- Status: VALIDADO COM `BLOCKER-001` ATIVO.
- Fontes oficiais: `polymarket_oficial_v2/Documentation/Trading/Orders/Create Order.md`; `polymarket_oficial_v2/API Reference/Orders/POST Send heartbeat.md`.
- Decisao: narrativa V2 descreve `heartbeat_id`, janela de 10s + buffer e cancelamento automatico; API Reference formal documenta apenas resposta `{status: ok}`.
- Impacto: heartbeat operacional definitivo, ordens reais abertas e LIVE_TRADING continuam bloqueados por `BLOCKER-001`.

### 8. Fees e tick size
- Status: VALIDADO V2.
- Fontes oficiais: `polymarket_oficial_v2/Documentation/Trading/Fees.md`; `polymarket_oficial_v2/API Reference/Orderbook & Pricing/GET Get CLOB market info.md`.
- Decisao: fees sao calculadas em match time; makers nao pagam fees; `feeRateBps` nao deve ser assinado na ordem V2. Tick size deve vir de mercado/token, com `getClobMarketInfo()` como fonte agregada.
- Impacto: qualquer modelo que injete fee na assinatura V1 esta obsoleto.

### 9. pUSD/collateral e balances/allowances
- Status: VALIDADO V2 COM PENDENCIA PARA CAMINHOS PRIVADOS/MUTAVEIS.
- Fontes oficiais: `polymarket_oficial_v2/Documentation/Core Concepts/Polymarket USD.md`; `polymarket_oficial_v2/Documentation/Resources/Contracts.md`; `polymarket_oficial_v2/API Reference/Overview/Rate Limits.md`; `polymarket_oficial_v2/Documentation/Resources/Error Codes.md`.
- Decisao: collateral operacional passa a ser pUSD `0xC011a7E12a19f7B1f670d46F03B03f3342E82DFB`; BUY exige saldo/allowance pUSD e SELL exige allowance de conditional tokens.
- Impacto: USDC.e como collateral direto fica obsoleto. Balances/allowances e approvals devem ser revalidados novamente antes de read-only privado, dry-run, relayer ou ordem.

### 10. Orderbook/pricing
- Status: VALIDADO V2 PARA READ-ONLY PUBLICO.
- Fontes oficiais: `polymarket_oficial_v2/API Reference/Orderbook & Pricing/GET Get order book.md`; `polymarket_oficial_v2/API Reference/Orderbook & Pricing/GET Get CLOB market info.md`; `polymarket_oficial_v2/API Reference/Orderbook & Pricing/GET Get market price.md`; `polymarket_oficial_v2/API Reference/Orderbook & Pricing/GET Get midpoint price.md`.
- Decisao: endpoints publicos read-only permanecem permitidos conceitualmente para Fase 11 futura, desde que autorizada explicitamente e usando `polymarket_oficial_v2/`.
- Impacto: este e o unico conjunto revalidado como candidato ao proximo passo, sem ordem, sem credencial e sem WS real.

### 11. WebSocket Market/User
- Status: VALIDADO V2 COM BLOQUEIO DE EXECUCAO REAL.
- Fontes oficiais: `polymarket_oficial_v2/Documentation/Trading/WebSocket/Market Channel.md`; `polymarket_oficial_v2/Documentation/Trading/WebSocket/User Channel.md`.
- Decisao: URLs Market/User permanecem documentadas; User Channel exige auth. WS nao e fonte unica de verdade.
- Impacto: nenhum WS real foi aberto. Uso futuro exige autorizacao de fase e reconciliacao por API.

### 12. Positions/trades/reconciliacao
- Status: VALIDADO V2 COMO CONTRATO DE RECONCILIACAO FUTURA.
- Fontes oficiais: `polymarket_oficial_v2/Documentation/Core Concepts/Order Lifecycle.md`; `polymarket_oficial_v2/API Reference/Trades/GET Get trades.md`; `polymarket_oficial_v2/API Reference/Profile/GET Get current positions for a user.md`; `polymarket_oficial_v2/API Reference/Profile/GET Get positions for a market.md`.
- Decisao: trades mantem estados `MATCHED`, `MINED`, `CONFIRMED`, `RETRYING`, `FAILED`; `match_time` e `bucket_index` podem ser necessarios para reconciliacao.
- Impacto: sem consulta real nesta etapa; reconciliacao privada fica para fase autorizada.

### 13. Rate limits/errors
- Status: VALIDADO V2.
- Fontes oficiais: `polymarket_oficial_v2/API Reference/Overview/Rate Limits.md`; `polymarket_oficial_v2/Documentation/Resources/Error Codes.md`; `polymarket_oficial_v2/Documentation/Resources/Matching Engine Restarts.md`.
- Decisao: respeitar limites oficiais por grupo; HTTP 425, 429, 500 e 503 exigem backoff/estado seguro.
- Impacto: futuros clientes devem ter throttle conservador e parser de erro defensivo.

### 14. Relayer/gasless
- Status: VALIDADO V2 COM BLOQUEIO PARA IMPLEMENTACAO.
- Fontes oficiais: `polymarket_oficial_v2/Documentation/Trading/Gasless Transactions.md`; `polymarket_oficial_v2/Documentation/Resources/Contracts.md`.
- Decisao: relayer V2 usa `https://relayer-v2.polymarket.com` e headers `RELAYER_API_KEY`, `RELAYER_API_KEY_ADDRESS`; cobre deploy wallet, approvals, split/merge/redeem e transfers.
- Impacto: nao criar relayer, approvals ou transacoes gasless nesta fase.

### 14.1 Distincao de credenciais e Builder Code
- Status: BLOQUEADO PARA AUTENTICACAO CLOB PRIVADA ATE CONFIRMACAO OFICIAL.
- Fontes oficiais: `polymarket_oficial_v2/Documentation/Trading/Orders/Order Attribution.md`; `polymarket_oficial_v2/Documentation/Builder Program/Builder Code.md`; `polymarket_oficial_v2/Documentation/Trading/Gasless Transactions.md`; `polymarket_oficial_v2/API Reference/Overview/Authentication.md`.
- Builder Code: identificador publico de atribuicao builder no CLOB V2, usado em campos de atribuicao da ordem. Nao e segredo e nao autentica endpoints privados.
- Builder/Relayer API Keys: chaves de escopo Builder/Relayer/gasless, usadas com headers Builder ou `RELAYER_API_KEY`/`RELAYER_API_KEY_ADDRESS` no Relayer. Nao substituem CLOB L2 API Credentials.
- CLOB L2 API Credentials: credenciais de escopo CLOB privado, usadas com `POLY_ADDRESS`, `POLY_SIGNATURE`, `POLY_TIMESTAMP`, `POLY_API_KEY` e `POLY_PASSPHRASE`.
- Decisao: nao usar Builder Code como `POLY_API_KEY`; nao usar Relayer API Key como CLOB L2 API Key; nao usar Builder Code para autenticar `/data/orders` ou `/trades`.
- Impacto: read-only privado CLOB permanece bloqueado por `AUTH-BLOCKER-001` ate confirmacao das credenciais CLOB L2/readonly corretas.

### 15. Contracts
- Status: VALIDADO V2.
- Fonte oficial: `polymarket_oficial_v2/Documentation/Resources/Contracts.md`.
- Decisao: Polygon chain id 137; usar CTF Exchange V2, Neg Risk CTF Exchange V2, pUSD, adapters e ramp contracts documentados em V2.
- Impacto: contratos V1 de Exchange e collateral direto estao obsoletos para nova implementacao.

## MAPA DE FONTES V1 HISTORICO - NAO USAR COMO FONTE ATIVA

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

### BLOCKER-002 - Polymarket CLOB V2 Migration
- Severidade: CRITICA
- Area: toda integracao Polymarket Global real.
- Status: RESOLVIDO DOCUMENTALMENTE PARA AUTORIZACAO FUTURA DA FASE 11 READ-ONLY PUBLICA.
- Data de criacao: 2026-05-01 17:24:13 -03:00.
- Data de resolucao documental: 2026-05-01 17:29:07 -03:00.
- Causa:
  - `polymarket_oficial_v2/` adicionou nova base oficial Global com CLOB V2, Exchange V2, pUSD, nova assinatura de ordem, fees em match time, endpoints/SDKs V2 e contratos V2.
  - CLOB V2 esta ativo desde 28/04/2026.
  - SDKs V1 e ordens assinadas V1 nao sao suportados em producao.
- Decisao de arquitetura:
  - Tratar `polymarket_oficial_v2/` como fonte ativa.
  - Tratar `polymarket_oficial_LEGACY_V1_NAO_USAR_COMO_FONTE_ATIVA/` apenas como historico/comparativo.
  - Nao usar `docs.polymarket.us`.
  - A revalidacao documental V2 foi concluida para permitir que Joannderson autorize explicitamente a Fase 11 read-only publica.
  - Read-only privado, dry-run, assinatura, API mutavel, WebSocket real, credenciais reais, ordem real ou qualquer integracao funcional continuam exigindo fase autorizada e validacao propria.
- Impacto imediato:
  - Contratos V1 antigos de ordem assinada, Exchange/verifyingContract, collateral USDC.e, feeRateBps assinado, nonce/taker e SDK V1 ficam obsoletos para producao.
  - Contratos ja criados em codigo para Polymarket devem ser tratados como pendentes de revalidacao V2 antes de uso operacional.
- Resultado:
  - Matriz ativa V2 criada neste Source Map.
  - Contratos V1 obsoletos e pontos que exigem ajuste futuro foram identificados.
  - `BLOCKER-002` nao bloqueia mais a autorizacao explicita da Fase 11 read-only publica.
- Acao obrigatoria remanescente:
  - Atualizar contratos compartilhados somente em fase autorizada posterior.
  - Manter `BLOCKER-001` separado e ativo ate decisao especifica sobre heartbeat.
  - Nao usar rotas privadas/mutaveis, credenciais, WS real, dry-run ou ordem real sem nova etapa autorizada.

### AUTH-BLOCKER-001 - CLOB Private Read-only Authentication
- Severidade: ALTA
- Area: Fase 11 read-only privado, CLOB V2 Global, CLOB L2 API Credentials, conta Google/Magic Link.
- Status: ATIVO.
- Data de criacao: 2026-05-01 18:47:08 -03:00.
- Data de atualizacao por suporte oficial: 2026-05-01 21:19:39 -03:00.
- Fonte: suporte oficial Polymarket, conforme atendimento registrado por Joannderson.
- Estado confirmado:
  - Conectividade publica CLOB/Gamma/Data API validada.
  - WebSocket publico Market Channel validado.
  - Relayer validado apenas no escopo Relayer/gasless.
  - CLOB privado read-only retorna `401 Unauthorized` em `GET /data/orders` e `GET /trades`.
- Confirmacoes do suporte oficial Polymarket:
  - Builder/Relayer API Keys sao diferentes de CLOB L2 API Credentials.
  - Builder/Relayer API Keys nao autenticam endpoints privados CLOB como `/data/orders` e `/trades`.
  - Endpoints privados CLOB exigem CLOB L2 credentials: `apiKey`, `secret` e `passphrase`.
  - CLOB L2 credentials sao criadas ou derivadas via autenticacao L1.
  - Autenticacao L1 exige assinatura EIP-712 com a private key da wallet.
  - Contas Google/Magic Link usam `POLY_PROXY`.
  - Para contas Google/Magic Link, gerar/derivar CLOB L2 credentials exige exportar a private key da Polymarket.
  - `POLY_ADDRESS` na autenticacao CLOB L2 deve ser o signer address derivado da private key.
  - O endereco exibido no perfil/UI da Polymarket e proxy/funder address e nao e o `POLY_ADDRESS` correto para CLOB L2.
  - Nao existe endpoint dedicado de "test credentials".
  - A forma segura de validar CLOB L2 credentials, apos derivadas, e usar endpoint autenticado somente leitura, como user trades ou open orders.
- Classificacao obrigatoria:
  - Builder Code: identificador publico de atribuicao builder no CLOB V2.
  - Builder/Relayer API Keys: escopo Builder/Relayer/gasless.
  - CLOB L2 API Credentials: escopo CLOB privado.
- Diagnostico final:
  - O erro `401` nao foi causado por letras maiusculas/minusculas no endereco.
  - As credenciais disponiveis no projeto eram de escopo Builder/Relayer, mas endpoints privados CLOB exigem CLOB L2 credentials derivadas via autenticacao L1.
  - Sem private key e sem derivacao L1/L2, o read-only privado CLOB nao pode avancar nesta fase.
- Decisoes:
  - Nao corrigir por tentativa e erro.
  - Nao usar private key.
  - Nao adicionar private key ao `.env`.
  - Nao importar private key no app.
  - Nao criar ou derivar credenciais nesta fase.
  - Nao implementar autenticacao privada CLOB nesta fase.
  - Nao usar Relayer API Key como se fosse CLOB L2 API Key.
  - Nao usar Builder Code como `POLY_API_KEY`.
  - Nao usar Builder Code para autenticar `/data/orders` ou `/trades`.
  - Nao usar profile/proxy address como `POLY_ADDRESS` para CLOB L2.
  - Nao avancar para endpoint mutavel.
  - Nao enviar ordem, cancelar ordem, criar dry-run dependente de conta real, liberar User Channel autenticado ou liberar LIVE_TRADING.
- Permitido ate nova decisao:
  - Read-only publico.
  - WebSocket publico Market Channel.
  - Gamma/Data API publica.
  - Simulacao local.
  - Mocks/stubs.
  - Contratos internos sem integracao privada real.
  - Desenvolvimento que nao dependa de private key nem CLOB privado.
- Proibido ate nova decisao:
  - Private key no `.env`, no codigo ou em logs.
  - Derivar CLOB L2 credentials.
  - `POST`/`DELETE` autenticado.
  - Ordem real.
  - Cancelamento real.
  - User Channel autenticado.
  - Tentativa cega de autenticacao.
- Criterio de desbloqueio:
  - Decisao futura explicita sobre politica segura de private key, signer, KMS ou secret management.
  - Somente apos autorizacao formal, gerar/derivar CLOB L2 credentials por fluxo seguro e repetir apenas GETs read-only privados documentados.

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
- CLOB V2 foi revalidado documentalmente contra `polymarket_oficial_v2/` para permitir autorizacao futura da Fase 11 read-only publica.
- LIVE_TRADING, ordens reais, ordens abertas dependentes de heartbeat, credenciais reais, WS real, dry-run e integracao funcional Polymarket real permanecem bloqueadas por `BLOCKER-001` e pelas fases ainda nao autorizadas.

---

## STATUS FINAL DA FASE 1
- Inventario oficial: CONCLUIDO.
- Autenticacao: VALIDADA.
- Ordens: VALIDADA COM BLOCKER-001 EM HEARTBEAT.
- WebSocket: VALIDADO.
- Tick size, fees e rate limits: VALIDADO.
- Mapa de fontes: CONCLUIDO.
- Proxima fase: BLOQUEADA para qualquer caminho que envolva LIVE_TRADING, ordens reais ou ordens abertas dependentes de heartbeat ate decisao sobre BLOCKER-001.

---

## STATUS FINAL DA REVALIDACAO V2
- Revalidacao documental V2: CONCLUIDA.
- `BLOCKER-002`: RESOLVIDO DOCUMENTALMENTE para autorizacao futura da Fase 11 read-only publica.
- `BLOCKER-001`: PERMANECE ATIVO para heartbeat operacional, LIVE_TRADING e ordens reais abertas.
- `AUTH-BLOCKER-001`: PERMANECE ATIVO para read-only privado CLOB, User Channel autenticado, dry-run dependente de conta real e qualquer fluxo que exija CLOB L2 credentials.
- Codigo de aplicacao: NAO ALTERADO.
- Integracao funcional no app, private key, assinatura L1/L2 derivada, dry-run dependente de conta real e ordem real: NAO CRIADOS.
- Validacoes read-only publicas, WebSocket publico Market Channel e Relayer GET read-only foram executadas e registradas na Fase 11.
- Proximo passo valido: continuar somente em itens que nao dependam de CLOB privado real, private key, User Channel autenticado, dry-run dependente de conta real ou LIVE_TRADING.
