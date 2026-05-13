# COCKPIT OBSERVACIONAL - MODELO DE SNAPSHOT VISUAL

## 1. Objetivo do snapshot visual

Definir o contrato documental do snapshot unificado que sera usado futuramente pelo Cockpit Observacional PUBLIC_READ_ONLY ao vivo.

O snapshot visual representa um unico quadro de exibicao do estado observado pelo Poly-Vortex, consolidando dados publicos Binance BTCUSDT, descoberta publica do mercado Polymarket BTC Up/Down 5min, orderbooks publicos Polymarket, tempo, latencia, idade dos dados, metricas calculadas, bloqueios ativos e nivel de validacao.

Esta etapa nao implementa coletores, chamadas HTTP, WebSocket, frontend, TUI ou qualquer integracao funcional. O objetivo e criar o contrato que impede ambiguidade entre dado real publico, simulacao, contrato local e integracao privada bloqueada.

## 2. Escopo permitido

- Definir o modelo documental `CockpitVisualSnapshot`.
- Definir sub-snapshots para Binance, Polymarket, metricas, latencia, qualidade de dados, validacao e bloqueios.
- Definir estados visuais e tratamento de dados incompletos.
- Definir regras de coerencia entre descoberta de mercado, orderbook, beat e rollover.
- Definir que todos os dados reais futuros desta fase devem ser PUBLIC_READ_ONLY.
- Definir que o snapshot pode ser usado por TUI, painel local simples ou logs estruturados somente leitura.

## 3. Escopo proibido

- Ler `.env`.
- Usar credenciais.
- Usar private key.
- Usar CLOB L2 real.
- Usar headers autenticados.
- Usar CLOB privado.
- Usar `/data/orders`.
- Usar CLOB `/trades` autenticado.
- Usar User Channel autenticado.
- Fazer POST ou DELETE.
- Enviar ordem.
- Cancelar ordem.
- Fazer Relayer submit.
- Resolver `AUTH-BLOCKER-001`.
- Resolver `BLOCKER-001`.
- Ativar `LIVE_TRADING`.

## 4. Contrato principal

O contrato futuro do snapshot visual deve ser conceitualmente:

```txt
CockpitVisualSnapshot
```

Campos obrigatorios:

- `snapshot_id`: identificador local do snapshot.
- `render_cycle_id`: identificador do ciclo visual que produziu o snapshot.
- `created_at`: timestamp local de criacao do snapshot.
- `local_time`: horario local usado na exibicao.
- `source_time`: horario de servidor publico quando disponivel.
- `visual_state`: estado visual consolidado do cockpit.
- `binance`: snapshot visual Binance.
- `polymarket_market`: snapshot visual da descoberta do mercado.
- `polymarket_orderbooks`: snapshots visuais dos orderbooks por outcome/token.
- `polymarket_time`: snapshot visual de tempo publico CLOB.
- `polymarket_market_params`: snapshot visual de tick size, fee rate e min order size quando publicos.
- `polymarket_ws`: snapshot visual do Market WebSocket publico quando disponivel.
- `computed_metrics`: snapshot das metricas calculadas.
- `latency`: snapshot de latencia consolidada.
- `data_quality`: snapshot de qualidade e frescor dos dados.
- `validation`: snapshot de nivel de validacao.
- `blockers`: snapshot dos bloqueios ativos.
- `warnings`: lista de avisos visuais nao sensiveis.

O snapshot deve ser tratado como imutavel apos criado. Uma tela ou log pode renderizar o snapshot, mas nao deve alterar o seu conteudo para esconder falhas, stale data ou bloqueios.

## 5. Sub-snapshots obrigatorios

### BinanceVisualSnapshot

- `symbol`: esperado inicialmente como `BTCUSDT`.
- `price`: preco atual quando disponivel.
- `best_bid`: melhor bid.
- `best_ask`: melhor ask.
- `spread`: diferenca entre best ask e best bid.
- `bid_depth_top_n`: profundidade agregada no topo quando disponivel.
- `ask_depth_top_n`: profundidade agregada no topo quando disponivel.
- `source_timestamp`: timestamp informado pela fonte quando disponivel.
- `received_at`: timestamp local de recebimento.
- `latency_ms`: latencia medida da coleta.
- `data_age_ms`: idade do dado no momento do snapshot.
- `source_status`: status da fonte.

Se ticker e orderbook vierem de ciclos diferentes, o snapshot deve expor timestamps e idades separadas ou marcar a composicao como `DELAYED`/`STALE_DATA`.

### PolymarketMarketVisualSnapshot

- `current_market_title`.
- `current_slug`.
- `current_condition_id`.
- `current_token_ids`.
- `current_outcomes`.
- `current_status`.
- `current_close_or_resolution_time`.
- `current_time_remaining_ms`.
- `next_market_title`.
- `next_slug`.
- `next_condition_id`.
- `next_token_ids`.
- `next_outcomes`.
- `next_close_or_resolution_time`.
- `discovery_timestamp`.
- `source_timestamps`.
- `confidence_score`.
- `discovery_reason`.
- `rollover_status`.
- `beat_eligibility_status`.
- `source_status`.

O snapshot visual nao deve promover mercado candidato para mercado confirmado. Essa decisao pertence ao algoritmo documental da Fase 21.2. Se a descoberta estiver incerta, a visualizacao deve expor a incerteza e impedir associacao de beat/delta a token ids fragilmente inferidos.

### PolymarketOrderbookVisualSnapshot

Cada outcome/token do mercado confirmado deve ter um item independente:

- `condition_id`.
- `token_id`.
- `outcome`.
- `best_bid`.
- `best_ask`.
- `spread`.
- `depth`.
- `orderbook_hash` quando publico.
- `orderbook_timestamp` quando publico.
- `source_timestamp`.
- `received_at`.
- `latency_ms`.
- `data_age_ms`.
- `source_status`.

Orderbooks so podem ser associados a token ids validados pela descoberta da Fase 21.2. Se o mercado estiver em estado candidato, expirado, bloqueado ou incerto, o snapshot deve marcar os orderbooks dependentes como `BLOCKED_BY_POLICY` ou `INSUFFICIENT_DATA`.

### PolymarketTimeVisualSnapshot

- `server_time`: horario publico do CLOB quando disponivel.
- `local_time`: horario local do Poly-Vortex.
- `skew_ms`: diferenca calculavel entre servidor e local.
- `latency_ms`: latencia da coleta.
- `data_age_ms`: idade do dado.
- `source_status`.

### PolymarketMarketParamsVisualSnapshot

- `condition_id`.
- `token_ids`.
- `tick_size`.
- `min_order_size`.
- `fee_rate`.
- `source_timestamp`.
- `received_at`.
- `latency_ms`.
- `data_age_ms`.
- `source_status`.

Campos indisponiveis publicamente devem ser exibidos como indisponiveis, nunca como zero ou valor assumido.

### PolymarketMarketWsVisualSnapshot

- `channel`: Market Channel publico.
- `condition_id`.
- `token_ids`.
- `last_event_type`.
- `last_event_timestamp`.
- `received_at`.
- `data_age_ms`.
- `heartbeat_or_liveness_status` quando aplicavel ao canal publico.
- `source_status`.

Este snapshot nao cobre User Channel autenticado. User Channel continua bloqueado por `AUTH-BLOCKER-001`.

### ComputedMetricsSnapshot

- `beat_binance_price`.
- `current_binance_price`.
- `binance_delta_from_beat`.
- `binance_direction_from_beat`: `UP`, `DOWN`, `FLAT` ou `INSUFFICIENT_DATA`.
- `beat_up_mid`.
- `current_up_mid`.
- `up_delta_from_beat`.
- `beat_down_mid`.
- `current_down_mid`.
- `down_delta_from_beat`.
- `polymarket_reaction_direction`: `UP_REPRICED`, `DOWN_REPRICED`, `MIXED`, `FLAT` ou `INSUFFICIENT_DATA`.
- `binance_move_abs`.
- `polymarket_up_move_abs`.
- `polymarket_down_move_abs`.
- `ofi`.
- `cvd`.
- `volatility_stddev`.
- `beat_reference`.
- `source_synchronization`.
- `divergence_status`.
- `divergence_reason`.
- `polymarket_btc_reference_price`.
- `polymarket_btc_reference_status`.
- `calculation_status`.
- `calculation_reason`.
- `input_data_age_max_ms`.
- `input_sources_used`.
- `PublicSeriesMetrics` quando houver serie pos-beat:
  - `sample_count`;
  - `binance_delta_last`;
  - `binance_delta_max`;
  - `binance_delta_min`;
  - `binance_volatility_stddev`;
  - `binance_direction_bias`;
  - `binance_accumulated_move`;
  - `binance_largest_move`;
  - `binance_smallest_move`;
  - `binance_velocity_per_second`;
  - `up_delta_last`;
  - `down_delta_last`;
  - `up_reaction_strength`;
  - `down_reaction_strength`;
  - `up_reaction_velocity_per_second`;
  - `down_reaction_velocity_per_second`;
  - `polymarket_reaction_direction`;
  - `reaction_quality`;
  - `visual_lag_status`;
  - `divergence_status`;
  - `divergence_reason`;
  - `ofi_status`;
  - `ofi_value`;
  - `cvd_status`;
  - `cvd_value`;
  - `metrics_status`;
  - `metrics_reason`.

Status de calculo permitidos: `OK`, `INSUFFICIENT_DATA`, `STALE_DATA` e `SOURCE_UNAVAILABLE`.

Metricas calculadas nao podem mascarar ausencia de dado. Se qualquer insumo obrigatorio estiver ausente, antigo ou associado ao mercado errado, o campo calculado deve ficar indisponivel com motivo explicito.

Regra semantica obrigatoria:

- `binance_delta_from_beat` mede o movimento do BTCUSDT na Binance desde o beat.
- `up_delta_from_beat` e `down_delta_from_beat` medem a reacao dos precos probabilisticos dos outcomes Polymarket desde o beat.
- Mid Up/Down da Polymarket nao e valor BTC.
- `divergence_status` mede apenas diferenca comportamental observacional entre Binance e Polymarket.
- Divergencia nao e sinal operacional e deve ser acompanhada de `signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY`.
- Quando nao houver campo publico oficial de referencia BTC da propria Polymarket, usar `polymarket_btc_reference_status=NOT_PUBLICLY_AVAILABLE` e nao inventar valor.
- `PublicSeriesMetrics` so pode ser calculado sobre amostras vinculadas ao mesmo slug, condition id, token ids e beat.
- OFI publico deve ser marcado como insuficiente se a serie nao tiver bid/ask/depth publico suficiente.
- CVD deve ser marcado como `CVD_PUBLIC_INSUFFICIENT_SOURCE` enquanto nao houver fonte publica confiavel de fluxo de trades na serie.

### LatencySnapshot

- `binance_ticker_latency_ms`.
- `binance_orderbook_latency_ms`.
- `gamma_discovery_latency_ms`.
- `clob_orderbook_latency_ms`.
- `clob_time_latency_ms`.
- `clob_market_params_latency_ms`.
- `market_ws_latency_or_age_ms`.
- `max_latency_ms`.
- `delayed_sources_count`.
- `stale_sources_count`.
- `source_unavailable_count`.
- `is_degraded`.

### DataQualitySnapshot

- `is_renderable`: indica se existe dado suficiente para desenhar a tela sem conclusoes falsas.
- `is_public_read_only`: deve permanecer `true` na Fase 21.
- `is_tradable`: deve permanecer `false`.
- `can_send_orders`: deve permanecer `false`.
- `can_cancel_orders`: deve permanecer `false`.
- `has_private_data`: deve permanecer `false`.
- `has_credentials`: deve permanecer `false`.
- `fresh_sources`.
- `stale_sources`.
- `unavailable_sources`.
- `blocked_sources`.

Nenhum dado antigo pode ser mostrado como atual. Snapshot parcial pode ser renderizado, desde que o estado visual indique degradacao, stale data ou indisponibilidade.

### ValidationLevelSnapshot

- `CONTRATO_LOCAL`: aprovado para este contrato documental.
- `MOCK_SIMULADO`: permitido em etapa futura quando necessario.
- `PUBLIC_READ_ONLY`: objetivo principal das futuras implementacoes autorizadas da Fase 21.
- `PRIVATE_REAL_BLOCKED`: preservado por `AUTH-BLOCKER-001`.
- `MUTABLE_REAL_BLOCKED`: preservado.
- `LIVE_TRADING_BLOCKED`: preservado.

`PRIVATE_REAL_VALIDATED` nao deve ser usado enquanto `AUTH-BLOCKER-001` estiver ativo.

### BlockerStatusSnapshot

- `active_blockers`: lista de bloqueios ativos.
- `auth_blocker_001_active`: deve permanecer `true`.
- `blocker_001_active`: deve permanecer `true`.
- `clob_private_blocked`: deve permanecer `true`.
- `private_key_blocked`: deve permanecer `true`.
- `clob_l2_real_blocked`: deve permanecer `true`.
- `user_channel_authenticated_blocked`: deve permanecer `true`.
- `real_order_blocked`: deve permanecer `true`.
- `real_cancel_blocked`: deve permanecer `true`.
- `live_trading_blocked`: deve permanecer `true`.
- `human_readable_status`: texto curto para exibicao visual.

O cockpit deve exibir claramente que a observacao ao vivo publica nao equivale a permissao para operar.

## 6. Estados visuais consolidados

Estados permitidos:

- `BOOTSTRAPPING`: aguardando primeiros dados publicos.
- `PUBLIC_DATA_LIVE`: dados publicos principais atuais e coerentes.
- `PUBLIC_DATA_PARTIAL`: parte das fontes publicas atualizada e parte indisponivel.
- `STALE`: dados antigos demais para serem tratados como atuais.
- `DEGRADED`: cockpit renderizavel, mas com fonte lenta, limitada ou parcial.
- `BLOCKED_SAFE`: operacao bloqueada por politica, sem falha tecnica necessariamente.
- `ERROR`: falha tecnica nao recuperada no ciclo.

A visualizacao deve preferir estado conservador. Se houver conflito entre estados, prevalece o mais restritivo para evitar interpretacao operacional errada.

## 7. Regras para dados incompletos

- Campo ausente deve ser exibido como indisponivel.
- Campo antigo deve ser marcado como stale.
- Ultimo snapshot valido pode ser mantido apenas com status stale, nunca como dado atual.
- Valor numerico desconhecido nao deve virar zero por conveniencia visual.
- Fonte bloqueada por politica nao deve ser tratada como erro tecnico.
- Ausencia de dado privado nao deve acionar fallback para credenciais, `.env` ou endpoint autenticado.

## 8. Coerencia de mercado, rollover e beat

O snapshot visual deve respeitar as regras da Fase 21.2:

- orderbook, metricas e beat devem pertencer ao `condition_id` atual confirmado;
- token ids usados no snapshot devem ser os token ids confirmados do mercado atual;
- durante `ROLLOVER_PENDING`, mercado atual e proximo mercado devem ser exibidos separadamente;
- apos `ROLLOVER_CONFIRMED`, token ids antigos devem ser descartados para novas metricas;
- beat nao pode ser herdado de mercado anterior;
- beat nao pode ser reutilizado apos rollover;
- se a confianca da descoberta for menor que 98%, selecao automatica deve bloquear.

## 9. Seguranca visual

- O snapshot nao deve conter segredos.
- O snapshot nao deve conter private key.
- O snapshot nao deve conter CLOB L2 credentials.
- O snapshot nao deve conter headers autenticados.
- O snapshot nao deve registrar `.env`.
- Logs derivados do snapshot devem preservar os mesmos limites.
- O snapshot nao deve criar caminho indireto para endpoint privado ou mutavel.

### Uso na Fase 30

Na Fase 30, o snapshot passa a alimentar a renderizacao local `--visual`.

Regras adicionais da implementacao:

- a tela terminal nao pode alterar o snapshot;
- a tela terminal nao pode buscar dados por conta propria fora do ciclo PUBLIC_READ_ONLY do cockpit;
- serie temporal exibida em `--visual` permanece em memoria e vinculada ao mesmo slug, condition id, token ids e beat;
- em rollover ou divergencia de identidade de mercado, a serie visual anterior deve ser expirada/limpa;
- a tela deve manter `signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY` visivel.

### Uso na Fase 30.2

Na Fase 30.2, o mesmo snapshot passa a alimentar tambem a web local PUBLIC_READ_ONLY:

```txt
cargo run -p vortex-core --bin cockpit_public_read_only -- --web
```

Regras adicionais:

- o endpoint local `/api/snapshot` deve derivar exclusivamente do `CockpitVisualSnapshot` e da serie publica em memoria;
- a pagina web nao pode chamar Binance ou Polymarket diretamente;
- links para Polymarket/Binance oficiais sao apenas auxiliares de comparacao humana;
- campos ausentes devem aparecer como `INSUFFICIENT_DATA`;
- a web local deve manter `signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY`, `is_tradable=false`, `can_send_orders=false` e `can_cancel_orders=false` visiveis;
- a web local nao pode criar botao de compra, venda, cancelamento, login, private key, simulador financeiro, sinal operacional ou intencao observacional.

## 10. Criterios para concluir a Fase 21.4

- Documento do modelo de snapshot visual criado.
- Contrato `CockpitVisualSnapshot` definido.
- Sub-snapshots de Binance, Polymarket, metricas, latencia, qualidade, validacao e bloqueios definidos.
- Estados visuais consolidados definidos.
- Regras para dados incompletos definidas.
- Regras de coerencia com descoberta, rollover e beat definidas.
- `CHECKLIST.md` atualizado.
- `CHANGELOG.md` atualizado.
- Nenhum codigo implementado.
- Nenhuma chamada real executada.
- Nenhuma leitura de `.env`.
- Nenhuma credencial usada.

## 11. Criterios de bloqueio

Bloquear se o modelo exigir credencial, private key, CLOB L2, endpoint privado, `/data/orders`, `/trades` autenticado, User Channel autenticado, POST/DELETE, Relayer submit, ordem real, cancelamento real, remocao de `AUTH-BLOCKER-001`, remocao de `BLOCKER-001` ou `LIVE_TRADING`.

Tambem bloquear se o snapshot permitir que dado antigo, parcial ou incerto seja exibido como atual e confiavel.

## 12. Classificacao de validacao

- `CONTRATO_LOCAL`: aprovado para a Fase 21.4.
- `MOCK_SIMULADO`: permitido para etapa futura.
- `PUBLIC_READ_ONLY`: planejado para implementacao futura autorizada.
- `PRIVATE_REAL_BLOCKED`: preservado.
- `MUTABLE_REAL_BLOCKED`: preservado.
- `LIVE_TRADING_BLOCKED`: preservado.

## 13. Proxima etapa valida

A proxima etapa valida, apos aprovacao humana explicita, e:

```txt
21.5 - Definir camada visual inicial
```

Essa etapa deve continuar sem private key, sem credenciais, sem CLOB privado, sem endpoint mutavel e sem `LIVE_TRADING`.
