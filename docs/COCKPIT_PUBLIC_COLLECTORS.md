# COCKPIT OBSERVACIONAL - COLETORES PUBLICOS AO VIVO

## 1. Objetivo dos Coletores Publicos

Definir tecnicamente os coletores publicos que serao usados futuramente pelo cockpit observacional `PUBLIC_READ_ONLY`.

Os coletores existem apenas para observabilidade visual. Eles nao executam operacao real, nao assinam mensagens, nao enviam ordens, nao cancelam ordens, nao leem saldo privado e nao alteram estado operacional real.

Este documento pertence a Fase 21.3. Ele nao implementa chamadas HTTP, WebSocket, clientes, tarefas async, TUI ou painel.

## 2. Lista de Coletores Planejados

- `BinanceBtcTickerCollector`.
- `BinanceBtcOrderbookCollector`.
- `PolymarketGammaMarketDiscoveryCollector`.
- `PolymarketClobOrderbookCollector`.
- `PolymarketClobTimeCollector`.
- `PolymarketClobMarketParamsCollector`.
- `PolymarketPublicMarketWebSocketCollector`.

Todos os coletores devem declarar:

- `requires_credentials=false`.
- `public_read_only=true`.
- `mutable=false`.

## 3. Fonte Permitida por Coletor

### 3.1 BinanceBtcTickerCollector

- Fonte publica prevista: Binance public market data para `BTCUSDT`.
- Metodo permitido: `GET` publico ou WebSocket publico em etapa futura autorizada.
- Dados esperados: symbol, preco atual, timestamp da fonte quando disponivel, horario de recebimento, latencia, idade do dado e status da fonte.
- Dados proibidos: conta Binance, saldo, ordens, chaves API, assinatura, endpoint privado.
- `requires_credentials=false`.
- `public_read_only=true`.
- `mutable=false`.

### 3.2 BinanceBtcOrderbookCollector

- Fonte publica prevista: Binance public orderbook/depth para `BTCUSDT`.
- Metodo permitido: `GET` publico ou WebSocket publico em etapa futura autorizada.
- Dados esperados: best bid, best ask, spread, profundidade top N, timestamp, latencia, idade do dado e status da fonte.
- Dados proibidos: conta Binance, open orders, trades privados, chaves API, assinatura, endpoint privado.
- `requires_credentials=false`.
- `public_read_only=true`.
- `mutable=false`.

### 3.3 PolymarketGammaMarketDiscoveryCollector

- Fonte publica prevista: Gamma public API para descoberta de mercados.
- Metodo permitido: `GET` publico em etapa futura autorizada.
- Dados esperados: campos do mercado atual e proximo candidato definidos em `docs/COCKPIT_MARKET_DISCOVERY.md`, score de confianca, rollover status, beat eligibility status e status da fonte.
- Dados proibidos: saldo, ordens privadas, fills privados, credenciais, CLOB L2, private key, endpoint privado.
- `requires_credentials=false`.
- `public_read_only=true`.
- `mutable=false`.

### 3.4 PolymarketClobOrderbookCollector

- Fonte publica prevista: CLOB public orderbook.
- Metodo permitido: `GET` publico em etapa futura autorizada.
- Dados esperados: market_id ou condition_id, token_id, outcome, best bid, best ask, spread, profundidade, hash/timestamp do orderbook quando publico, latencia, idade do dado e status da fonte.
- Dados proibidos: `/data/orders`, `/trades` autenticado, User Channel autenticado, L2 headers, ordem real, cancelamento real.
- Dependencia: so pode operar sobre mercado/token validado pela descoberta da Fase 21.2.
- `requires_credentials=false`.
- `public_read_only=true`.
- `mutable=false`.

### 3.5 PolymarketClobTimeCollector

- Fonte publica prevista: CLOB public server time.
- Metodo permitido: `GET` publico em etapa futura autorizada.
- Dados esperados: server_time, local_time, skew_ms quando calculavel, latencia e status da fonte.
- Dados proibidos: qualquer autenticacao, conta, ordem, saldo ou endpoint privado.
- `requires_credentials=false`.
- `public_read_only=true`.
- `mutable=false`.

### 3.6 PolymarketClobMarketParamsCollector

- Fonte publica prevista: CLOB public market params, incluindo tick size, fee-rate e min order size quando publicos/aplicaveis.
- Metodo permitido: `GET` publico em etapa futura autorizada.
- Dados esperados: tick size, min order size, fee-rate ou fee details quando publicos, market_id/condition_id/token_id relacionados, latencia, idade do dado e status da fonte.
- Dados proibidos: balances/allowances privados, CLOB privado, POST/DELETE, approvals, Relayer submit.
- Dependencia: deve usar somente mercado/token validado pela descoberta da Fase 21.2.
- `requires_credentials=false`.
- `public_read_only=true`.
- `mutable=false`.

### 3.7 PolymarketPublicMarketWebSocketCollector

- Fonte publica prevista: Polymarket Market WebSocket publico.
- Metodo permitido: WebSocket publico em etapa futura autorizada.
- Dados esperados: eventos publicos de mercado/orderbook/trade signal permitidos pela documentacao V2, timestamp de evento, received_at, latencia estimada, idade do dado e status da fonte.
- Dados proibidos: User Channel autenticado, L2 headers, private key, ordens privadas, fills privados, saldo, cancelamento, submit.
- Regra: WebSocket publico nunca e fonte unica de verdade; deve ser reconciliado com CLOB public REST quando aplicavel.
- `requires_credentials=false`.
- `public_read_only=true`.
- `mutable=false`.

## 4. Contrato de Saida por Coletor

### 4.1 BinanceTickerSnapshot

- `symbol`.
- `price`.
- `timestamp`.
- `source_timestamp`.
- `received_at`.
- `latency_ms`.
- `data_age_ms`.
- `source_status`.

### 4.2 BinanceOrderbookSnapshot

- `symbol`.
- `best_bid`.
- `best_ask`.
- `spread`.
- `bid_depth_top_n`.
- `ask_depth_top_n`.
- `timestamp`.
- `latency_ms`.
- `data_age_ms`.
- `source_status`.

### 4.3 PolymarketMarketDiscoverySnapshot

- `current_market_title`.
- `current_slug`.
- `current_condition_id`.
- `current_token_ids`.
- `current_outcomes`.
- `current_close_or_resolution_time`.
- `current_time_remaining_ms`.
- `next_market_title`.
- `next_slug`.
- `next_condition_id`.
- `next_token_ids`.
- `next_outcomes`.
- `next_close_or_resolution_time`.
- `confidence_score`.
- `discovery_reason`.
- `rollover_status`.
- `beat_eligibility_status`.
- `discovery_timestamp`.
- `source_timestamps`.
- `source_status`.

### 4.4 PolymarketOrderbookSnapshot

- `market_id`.
- `condition_id`.
- `token_id`.
- `outcome`.
- `best_bid`.
- `best_ask`.
- `spread`.
- `depth`.
- `orderbook_hash`.
- `orderbook_timestamp`.
- `latency_ms`.
- `data_age_ms`.
- `source_status`.

### 4.5 PolymarketTimeSnapshot

- `server_time`.
- `local_time`.
- `skew_ms`.
- `latency_ms`.
- `source_status`.

### 4.6 PolymarketMarketParamsSnapshot

- `market_id`.
- `condition_id`.
- `token_id`.
- `tick_size`.
- `min_order_size`.
- `fee_rate_or_details`.
- `timestamp`.
- `latency_ms`.
- `data_age_ms`.
- `source_status`.

### 4.7 PolymarketMarketWsSnapshot

- `market_id`.
- `condition_id`.
- `token_id`.
- `event_type`.
- `event_timestamp`.
- `received_at`.
- `latency_ms`.
- `data_age_ms`.
- `sequence_or_hash`.
- `source_status`.

## 5. Erros e Status por Coletor

Todos os coletores devem retornar um destes estados:

- `OK`: dado publico atual e suficiente.
- `DELAYED`: resposta/evento recebido com atraso relevante.
- `STALE_DATA`: ultimo dado excedeu idade maxima permitida.
- `INSUFFICIENT_DATA`: resposta publica nao contem campos obrigatorios.
- `SOURCE_UNAVAILABLE`: fonte publica indisponivel ou sem resposta.
- `RATE_LIMITED`: limite publico atingido ou provavel.
- `ERROR`: erro inesperado, parse invalido ou estado incoerente.
- `BLOCKED_BY_POLICY`: coleta exigiria credencial, endpoint privado, chamada mutavel ou mercado nao confirmado.

Nenhum status pode mascarar falha como sucesso. Dados incompletos devem aparecer como indisponiveis ou degradados.

## 6. Politica de Timeout, Retry e Backoff

Politica inicial documental:

- Timeout maximo sugerido por fonte REST publica: 2 segundos.
- Timeout maximo sugerido para primeiro evento WebSocket publico: 5 segundos.
- Tentativas maximas por ciclo visual: 2 tentativas para REST publico.
- Backoff inicial sugerido: 250ms.
- Backoff maximo sugerido: 2 segundos.
- Backoff deve ter jitter em etapa futura de implementacao.
- O cockpit nunca deve disparar requisicoes em loop sem limite.
- HTTP 429 ou sinal equivalente deve retornar `RATE_LIMITED` e aplicar backoff; nao deve insistir no mesmo ciclo.
- Falha 5xx, timeout ou indisponibilidade deve retornar `SOURCE_UNAVAILABLE` ou `ERROR`, conforme o caso.
- Resposta malformada, sem campos obrigatorios ou contraditoria deve retornar `INSUFFICIENT_DATA` ou `ERROR`.
- Latencia acima do limite futuro deve marcar `DELAYED` ou `DEGRADED`.
- Ultimo snapshot valido pode ser mantido apenas como `STALE_DATA`, nunca como atual.

Limites finais por fonte ainda devem ser calibrados com base em medicao publica e rate limits oficiais antes de implementacao.

## 7. Politica Anti-Dado Antigo

Nenhum dado antigo pode ser mostrado como se fosse atual.

Limites documentais iniciais:

- Binance ticker: TODO calibrar; ate calibracao, exigir exibicao de `data_age_ms`.
- Binance orderbook: TODO calibrar; ate calibracao, exigir exibicao de `data_age_ms`.
- Gamma market discovery: TODO calibrar; deve ser revalidado antes e durante rollover.
- CLOB orderbook: TODO calibrar; deve exibir `orderbook_timestamp` quando publico e `data_age_ms`.
- CLOB time: TODO calibrar; deve exibir `skew_ms` quando calculavel.
- CLOB market params: TODO calibrar; pode ser menos frequente, mas nao pode ser usado se mercado/token mudou.
- Market WebSocket publico: TODO calibrar; evento atrasado deve ser `DELAYED` ou `STALE_DATA`.

Ate os limites serem calibrados, o cockpit deve preferir marcar dados como `STALE_DATA`/`INSUFFICIENT_DATA` quando houver duvida.

## 8. Integracao com Descoberta de Mercado e Rollover

Coletores dependentes de mercado/token so podem operar sobre mercado confirmado pela logica da Fase 21.2.

Se a descoberta estiver em:

- `CURRENT_MARKET_CANDIDATE`.
- `MULTIPLE_CANDIDATES`.
- `MARKET_DISCOVERY_BLOCKED`.
- `MARKET_EXPIRED` sem proximo confirmado.
- `MARKET_DISCOVERY_UNCERTAIN`.

entao coletores dependentes de `market_id`, `condition_id` ou `token_id` devem retornar `BLOCKED_BY_POLICY` ou `INSUFFICIENT_DATA`.

Durante `ROLLOVER_PENDING`:

- O orderbook do mercado atual pode ser exibido como confirmado apenas ate expirar.
- O orderbook do proximo mercado deve ser exibido como candidato, nao confirmado.
- Metricas que dependem de beat/delta devem indicar que rollover esta pendente.

Apos `ROLLOVER_CONFIRMED`:

- Token ids antigos devem ser descartados.
- Snapshots antigos devem ser marcados como `STALE_DATA`.
- Beat, delta, OFI, CVD e volatilidade devem usar somente o mercado confirmado novo.

## 9. Seguranca Operacional

- Nenhum coletor pode acessar `.env`.
- Nenhum coletor pode aceitar secret como entrada.
- Nenhum coletor pode montar header autenticado.
- Nenhum coletor pode chamar endpoint privado.
- Nenhum coletor pode executar chamada mutavel.
- Nenhum coletor pode alterar estado de operacao real.
- Nenhum coletor pode alterar feature flag.
- Nenhum coletor pode tentar resolver `AUTH-BLOCKER-001`.
- Nenhum coletor pode tentar resolver `BLOCKER-001`.
- Nenhum coletor pode ativar `LIVE_TRADING`.
- Logs e snapshots devem passar por redaction defensiva, mesmo que o escopo seja publico.

## 10. Criterios para Concluir a 21.3

- Documento `docs/COCKPIT_PUBLIC_COLLECTORS.md` criado.
- Coletores publicos definidos.
- Fonte publica, metodo permitido e proibicoes definidos por coletor.
- `requires_credentials=false`, `public_read_only=true` e `mutable=false` definidos para todos os coletores.
- Contratos de snapshot definidos.
- Status de erro definidos.
- Politica de timeout/retry/backoff definida.
- Politica anti-dado antigo definida.
- Integracao com descoberta/rollover definida.
- Bloqueios preservados.
- `CHECKLIST.md` atualizado.
- `CHANGELOG.md` atualizado.
- Nenhum codigo implementado.
- Nenhuma chamada real executada.
- Nenhuma leitura de `.env`.
- Nenhuma credencial usada.

## 11. Criterios de Bloqueio

Bloquear se qualquer coletor exigir:

- Credencial.
- Private key.
- CLOB L2.
- Endpoint privado.
- `/data/orders`.
- CLOB `/trades` autenticado.
- User Channel autenticado.
- `POST` ou `DELETE`.
- Relayer submit.
- Ordem real.
- Cancelamento real.
- Resolucao de `AUTH-BLOCKER-001`.
- Resolucao de `BLOCKER-001`.
- `LIVE_TRADING`.
- Mercado/token nao confirmado pela descoberta da Fase 21.2.

## 12. Classificacao de Validacao

- `CONTRATO_LOCAL`: aprovado para esta etapa documental.
- `MOCK_SIMULADO`: permitido para etapa futura.
- `PUBLIC_READ_ONLY`: planejado para implementacao futura autorizada.
- `PRIVATE_REAL_BLOCKED`: preservado.
- `MUTABLE_REAL_BLOCKED`: preservado.
- `LIVE_TRADING_BLOCKED`: preservado.

## 13. Proxima Etapa Valida

Apos aprovacao humana explicita da 21.3, a proxima etapa valida e:

`21.4 - Definir modelo de snapshot visual`.

Essa proxima etapa deve continuar sem private key, sem credenciais, sem CLOB privado, sem chamada mutavel, sem ordem real, sem cancelamento real e sem `LIVE_TRADING`.
