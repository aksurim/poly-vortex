# COCKPIT OBSERVACIONAL PUBLIC_READ_ONLY - ESCOPO VISUAL

## 1. Objetivo

Definir o escopo visual minimo do cockpit observacional `PUBLIC_READ_ONLY` ao vivo do Poly-Vortex.

O cockpit deve permitir que o operador humano acompanhe, em uma unica superficie visual, se o sistema esta enxergando corretamente dados publicos reais de Binance e Polymarket, sem liberar integracao privada, credenciais, ordem real, cancelamento real ou `LIVE_TRADING`.

Esta definicao pertence a Fase 21.1 e nao implementa coletores, chamadas HTTP, WebSocket, painel, TUI ou qualquer codigo de aplicacao.

## 2. Escopo Permitido

- Exibir dados publicos futuros de Binance `BTCUSDT`.
- Exibir dados publicos futuros de Polymarket BTC Up/Down 5min.
- Exibir metricas calculadas localmente a partir de dados publicos.
- Exibir estado operacional interno do bot.
- Exibir bloqueios ativos e nivel de validacao atual.
- Exibir status por fonte, timestamp, idade do dado e latencia.
- Marcar dados indisponiveis explicitamente, sem assumir estado ideal.
- Usar `CONTRATO_LOCAL` e `MOCK_SIMULADO` para definir e testar formato visual em etapas futuras.
- Usar `PUBLIC_READ_ONLY` como objetivo principal da Fase 21.

## 3. Escopo Proibido

- Ler `.env`.
- Ler, exibir, registrar ou validar qualquer segredo.
- Usar credenciais.
- Usar headers autenticados.
- Usar private key.
- Usar CLOB L2 credentials reais.
- Usar CLOB privado.
- Usar `/data/orders`.
- Usar CLOB `/trades` autenticado.
- Usar User Channel autenticado.
- Fazer `POST` ou `DELETE`.
- Enviar ordem real.
- Cancelar ordem real.
- Fazer Relayer submit.
- Alterar feature flags para liberar operacao real.
- Resolver `AUTH-BLOCKER-001`.
- Resolver `BLOCKER-001`.
- Ativar `LIVE_TRADING`.

## 4. Dados Obrigatorios

### 4.1 Binance BTCUSDT

- `symbol`: deve ser `BTCUSDT`.
- `current_price`: preco atual observado.
- `best_bid`: melhor preco de compra.
- `best_ask`: melhor preco de venda.
- `spread`: diferenca entre `best_ask` e `best_bid`.
- `data_timestamp`: timestamp do dado recebido ou inferido da fonte publica.
- `data_age_ms`: idade do dado em milissegundos no momento da renderizacao.
- `collection_latency_ms`: latencia medida da coleta.
- `source_status`: status visual da fonte Binance.

### 4.2 Polymarket BTC Up/Down 5min

- `market_title`: titulo/pergunta do mercado.
- `slug`: slug publico do mercado.
- `condition_id`: identificador da condicao.
- `token_ids`: token ids dos outcomes.
- `outcomes`: nomes dos outcomes.
- `market_status`: status publico do mercado.
- `close_or_resolution_time`: horario de fechamento/resolucao quando disponivel.
- `time_remaining_ms`: tempo regressivo/tempo restante quando calculavel.
- `outcome_best_bid`: melhor bid por outcome.
- `outcome_best_ask`: melhor ask por outcome.
- `outcome_spread`: spread por outcome.
- `last_trade_price`: ultimo preco negociado quando publico.
- `tick_size`: tick size publico do mercado/token.
- `min_order_size`: tamanho minimo publico do mercado/token.
- `orderbook_hash`: hash do orderbook quando disponivel.
- `orderbook_timestamp`: timestamp do orderbook quando disponivel.
- `collection_latency_ms`: latencia medida da coleta.
- `source_status`: status visual da fonte Polymarket.

### 4.3 Tempo e Sincronia

- `server_time`: horario publico do servidor quando disponivel.
- `local_time`: horario local da maquina.
- `market_time_remaining`: tempo restante do mercado ou estimativa explicita.
- `data_age_by_source`: idade do dado por fonte.
- `clock_or_source_skew`: divergencia de tempo relevante entre fontes quando calculavel.

### 4.4 Metricas Calculadas

- `binance_polymarket_delta`: delta Binance vs Polymarket.
- `ofi`: Order Flow Imbalance.
- `cvd`: Cumulative Volume Delta.
- `volatility_std_dev`: volatilidade/desvio padrao.
- `beat`: marco de referencia do ciclo visual/operacional.
- `source_sync_status`: divergencia ou sincronizacao entre fontes.
- `calculation_status`: status do calculo.

Os calculos devem permitir os seguintes estados:

- `OK`: calculo disponivel e consistente.
- `INSUFFICIENT_DATA`: dados insuficientes para calcular.
- `STALE_DATA`: dados antigos demais para confiar.
- `SOURCE_UNAVAILABLE`: fonte obrigatoria indisponivel.

### 4.5 Estado Operacional

- `operational_mode`.
- `bot_state`.
- `feature_flags`.
- `active_blockers`.
- `validation_levels`.

Os niveis de validacao exibidos devem incluir:

- `CONTRATO_LOCAL`.
- `MOCK_SIMULADO`.
- `PUBLIC_READ_ONLY`.
- `PRIVATE_REAL_BLOCKED`.
- `MUTABLE_REAL_BLOCKED`.
- `LIVE_TRADING_BLOCKED`.

### 4.6 Seguranca Visual

O cockpit deve exibir claramente que os seguintes itens estao bloqueados:

- CLOB privado.
- `/data/orders`.
- CLOB `/trades` autenticado.
- User Channel autenticado.
- Private key.
- CLOB L2 real.
- Ordem real.
- Cancelamento real.
- Relayer submit.
- `LIVE_TRADING`.
- Resolucao de `AUTH-BLOCKER-001`.
- Resolucao de `BLOCKER-001`.

## 5. Estados Visuais Esperados

- `BOOTSTRAPPING`: cockpit iniciado, ainda sem snapshot suficiente.
- `PUBLIC_DATA_LIVE`: dados publicos ao vivo chegando.
- `PUBLIC_DATA_PARTIAL`: pelo menos uma fonte publica esta indisponivel ou incompleta.
- `STALE`: dados exibidos ultrapassaram idade maxima futura definida.
- `DEGRADED`: dados publicos existem, mas ha latencia alta, divergencia ou calculo indisponivel.
- `BLOCKED_SAFE`: superficie privada, mutavel ou live permanece bloqueada conforme esperado.
- `ERROR`: erro documental, estrutural ou de consistencia impede aprovar a visualizacao.

Nenhum estado visual pode sugerir que o bot esta autorizado a operar, enviar ordem, cancelar ordem ou usar saldo privado.

## 6. Status Possiveis por Fonte

- `OK`: fonte publica disponivel e dado visual atual.
- `DELAYED`: fonte respondeu, mas dado esta atrasado.
- `STALE_DATA`: dado antigo demais para uso visual confiavel.
- `INSUFFICIENT_DATA`: resposta publica nao contem campos suficientes.
- `SOURCE_UNAVAILABLE`: fonte publica indisponivel.
- `RATE_LIMITED`: limite publico atingido ou provavel.
- `ERROR`: erro inesperado tratado explicitamente.
- `BLOCKED_BY_POLICY`: fonte solicitada e privada, mutavel ou dependente de credencial e deve permanecer bloqueada.

## 7. Criterios Minimos para Concluir a 21.1

- Documento de escopo visual criado em `docs/COCKPIT_OBSERVACIONAL_SCOPE.md`.
- Binance `BTCUSDT` possui lista de campos visuais obrigatorios.
- Polymarket BTC Up/Down 5min possui lista de campos visuais obrigatorios.
- Metricas calculadas possuem lista de campos e status de calculo.
- Estado operacional possui campos obrigatorios.
- Bloqueios ativos aparecem como requisito visual.
- Escopo permitido e proibido esta documentado.
- Criterios de bloqueio estao documentados.
- Classificacao de validacao esta documentada.
- `CHECKLIST.md` e `CHANGELOG.md` atualizados.
- Nenhum codigo, coletor, chamada HTTP, WebSocket, credencial, `.env`, ordem ou cancelamento real foi criado.

## 8. Criterios de Bloqueio

A 21.1 deve bloquear se qualquer definicao exigir:

- Credencial ou segredo.
- Private key.
- CLOB L2 real.
- CLOB privado.
- `/data/orders`.
- CLOB `/trades` autenticado.
- User Channel autenticado.
- `POST` ou `DELETE`.
- Ordem real.
- Cancelamento real.
- Relayer submit.
- Resolucao de `AUTH-BLOCKER-001`.
- Resolucao de `BLOCKER-001`.
- Ativacao de `LIVE_TRADING`.
- Identificacao do mercado BTC Up/Down 5min por hardcode fragil.
- Confianca inferior a 98% para decisao documental critica.

## 9. Classificacao de Validacao

- `CONTRATO_LOCAL`: permitido nesta etapa para definir formato, campos e criterios.
- `MOCK_SIMULADO`: permitido em etapa futura para validar renderizacao sem rede.
- `PUBLIC_READ_ONLY`: objetivo principal da Fase 21, somente apos autorizacao das subetapas correspondentes.
- `PRIVATE_REAL_BLOCKED`: preservado.
- `MUTABLE_REAL_BLOCKED`: preservado.
- `LIVE_TRADING_BLOCKED`: preservado.

## 10. Proxima Etapa Valida

Apos aprovacao humana explicita da 21.1, a proxima etapa valida e:

`21.2 - Definir descoberta publica do mercado BTC Up/Down 5min`.

Essa etapa ainda nao deve implementar coletores reais sem autorizacao explicita. A descoberta deve usar apenas Gamma public API e CLOB public data, sem credenciais, sem endpoint privado e sem hardcode fragil.
