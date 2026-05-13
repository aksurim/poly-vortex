# COCKPIT OBSERVACIONAL - DESCOBERTA PUBLICA DE MERCADO BTC UP/DOWN 5MIN

## 1. Objetivo da Descoberta Publica

Definir o metodo documental para o cockpit identificar o mercado Polymarket BTC Up/Down 5min ativo e o proximo mercado candidato da sequencia usando somente dados publicos.

Este contrato pertence a Fase 21.2. Ele nao implementa coletor real, nao executa chamada HTTP, nao cria WebSocket e nao acessa `.env`.

O aprendizado operacional de projetos anteriores e tratado apenas como risco conhecido: evitar mercado encerrado, evitar token antigo, preparar rollover antes da expiracao e garantir que beat/delta pertencam a janela correta. Nenhum codigo, arquitetura ou arquivo de projeto anterior deve ser importado ou usado como fonte do Poly-Vortex.

## 2. Fontes Permitidas

- Gamma public API.
- CLOB public market/orderbook endpoints.
- CLOB public time endpoint, se necessario.
- Documentacao oficial local `polymarket_oficial_v2/`.
- `POLYMARKET_SOURCE_MAP.md` como mapa de decisoes e bloqueios.

As fontes permitidas so podem ser usadas em etapa futura autorizada. Nesta Fase 21.2 elas sao apenas definidas documentalmente.

## 3. Fontes Proibidas

- CLOB privado.
- `/data/orders`.
- CLOB `/trades` autenticado.
- User Channel autenticado.
- Qualquer credencial.
- Qualquer private key.
- Qualquer header autenticado.
- Qualquer `POST` ou `DELETE`.
- Qualquer Relayer submit.
- Qualquer leitura de `.env`.
- Qualquer dado de saldo privado, ordem privada ou fill privado.

## 4. Criterios Candidatos para Mercado BTC Up/Down 5min

Um mercado so pode ser candidato se todos os criterios obrigatorios forem satisfeitos:

- Mercado ativo.
- Mercado nao fechado.
- Titulo, slug ou pergunta compativel com Bitcoin/BTC.
- Janela temporal compativel com aproximadamente 5 minutos.
- Outcomes compativeis com Up/Down ou equivalentes documentais.
- `condition_id` presente.
- `token_ids` presentes para todos os outcomes relevantes.
- `close_or_resolution_time` presente ou inferivel por campo publico confiavel.
- Orderbook publico disponivel para os token ids candidatos.
- Liquidez minima observavel no orderbook publico.
- Tick size e min order size disponiveis quando publicos.

Campos ausentes, ambiguos ou conflitantes devem reduzir a confianca. Se qualquer campo obrigatorio impedir verificacao segura, o resultado deve bloquear a selecao automatica.

## 5. Estrategia Anti-Hardcode

A descoberta nao pode depender de:

- `token_id` fixo.
- Slug fixo.
- `market_id` fixo.
- `condition_id` fixo.
- Mercado manual salvo permanentemente.
- Lista estatica de mercados.
- Ordem fixa de retorno de API.

Cache temporario e permitido apenas em etapa futura e com expiracao curta. Todo cache deve ser revalidado contra:

- Tempo restante do mercado.
- Status ativo/fechado.
- `condition_id` e `token_ids`.
- Outcomes.
- Orderbook publico disponivel.
- Idade dos dados.
- Ausencia de candidato conflitante com maior confianca.

Cache vencido, divergente ou sem orderbook publico atual deve ser descartado. O cockpit nunca deve manter token ids antigos depois de expiracao ou rollover confirmado.

## 6. Modelo de Ciclo de Mercado

Estados documentais futuros:

- `NO_MARKET_SELECTED`: nenhum mercado selecionado.
- `CURRENT_MARKET_CANDIDATE`: existe candidato atual, mas ainda sem confianca suficiente.
- `CURRENT_MARKET_CONFIRMED`: mercado atual confirmado com confianca >= 98%.
- `NEXT_MARKET_CANDIDATE`: proximo mercado candidato identificado antes do fim do atual.
- `ROLLOVER_PENDING`: mercado atual esta proximo do fim e ha tentativa de preparar troca.
- `ROLLOVER_CONFIRMED`: troca confirmada para novo mercado com confianca >= 98%.
- `MARKET_EXPIRED`: mercado atual expirou ou fechou.
- `MARKET_DISCOVERY_BLOCKED`: descoberta bloqueada por baixa confianca, conflito, fonte indisponivel, politica ou divergencia documental.

Transicoes automaticas so podem ocorrer quando preservarem `PUBLIC_READ_ONLY` e nunca exigirem credencial, endpoint privado ou chamada mutavel.

## 7. Rollover Entre Mercados

O cockpit deve preparar rollover antes do mercado atual expirar.

Regras documentais:

- Detectar que o mercado atual esta proximo do fim por `time_remaining_ms`, status publico ou campo publico equivalente.
- Procurar e classificar proximo mercado candidato antes da expiracao do atual.
- Impedir uso de `token_ids` antigos apos `MARKET_EXPIRED` ou `ROLLOVER_CONFIRMED`.
- Trocar de mercado somente quando o novo candidato tiver confianca >= 98%.
- Bloquear se houver multiplos candidatos sem diferenca de confianca suficiente.
- Bloquear se nenhum proximo mercado for encontrado quando rollover for exigido.
- Bloquear se o atual expirou e o proximo ainda nao foi confirmado.
- Registrar motivo de rollover e campos que sustentam a decisao futura.

Durante `ROLLOVER_PENDING`, o cockpit pode exibir mercado atual e proximo candidato, mas deve marcar claramente qual mercado e confirmado e qual ainda e candidato.

## 8. Beat e Janela Correta

O `beat` so pode ser considerado valido se:

- Pertence ao `market_id` ou `condition_id` atual confirmado.
- Usa `token_ids` do mercado confirmado.
- Foi capturado dentro da janela temporal esperada do mercado.
- Nao foi herdado de mercado anterior.
- Nao foi reutilizado apos rollover.
- Possui timestamp.
- Possui idade do dado aceitavel.
- Esta associado ao mesmo snapshot visual usado para delta e metricas relacionadas.

O `beat` deve ser rejeitado ou marcado como `STALE_DATA`/`INSUFFICIENT_DATA` quando:

- O mercado atual mudou.
- O rollover foi confirmado.
- O token id nao pertence ao mercado confirmado.
- O timestamp esta fora da janela do mercado.
- A idade do dado excede limite futuro definido.
- A descoberta esta em `CURRENT_MARKET_CANDIDATE`, `ROLLOVER_PENDING` sem confirmacao, `MARKET_EXPIRED` ou `MARKET_DISCOVERY_BLOCKED`.

Delta, OFI, CVD e volatilidade nao podem ser apresentados como coerentes se o beat estiver associado ao mercado errado.

Apos o beat valido, deltas devem preservar semantica separada:

- movimento Binance mede o BTCUSDT publico desde o beat;
- reacao Polymarket mede apenas precos probabilisticos dos outcomes Up/Down desde o beat;
- divergencia Binance x Polymarket e observacional e nao autoriza sinal operacional.

## 9. Score de Confianca

Selecao automatica exige confianca >= 98%.

Pontuacao documental sugerida:

- 18 pontos: compatibilidade BTC/Bitcoin no titulo, slug ou pergunta.
- 14 pontos: janela temporal aproximadamente 5 minutos.
- 14 pontos: mercado ativo e nao fechado.
- 12 pontos: outcomes compativeis com Up/Down ou equivalentes.
- 12 pontos: `condition_id` e `token_ids` completos.
- 10 pontos: orderbook publico disponivel para os token ids.
- 8 pontos: tempo restante coerente com a janela.
- 6 pontos: ausencia de candidatos conflitantes.
- 4 pontos: liquidez minima observavel.
- 2 pontos: tick size e min order size publicos disponiveis.

Total: 100 pontos.

Regras:

- `confidence_score >= 98`: permite `MARKET_FOUND_CONFIDENT`.
- `confidence_score < 98`: retorna `MARKET_FOUND_LOW_CONFIDENCE` ou `MARKET_DISCOVERY_UNCERTAIN` e solicita decisao humana.
- Multiplos candidatos com score alto, mas sem desempate documental forte, retornam `MULTIPLE_CANDIDATES`.
- Ausencia de orderbook publico para token ids candidatos impede selecao automatica.
- Qualquer dependencia de endpoint privado ou credencial retorna `BLOCKED_BY_POLICY`.

## 10. Estados de Resultado

- `MARKET_FOUND_CONFIDENT`: mercado atual encontrado com confianca >= 98%.
- `MARKET_FOUND_LOW_CONFIDENCE`: mercado candidato encontrado, mas abaixo de 98%.
- `MULTIPLE_CANDIDATES`: multiplos candidatos impedem selecao segura.
- `MARKET_NOT_FOUND`: nenhum mercado atual encontrado.
- `NEXT_MARKET_NOT_FOUND`: proximo mercado nao encontrado quando exigido.
- `MARKET_EXPIRED`: mercado atual expirou, fechou ou nao deve mais receber beat/delta.
- `ROLLOVER_PENDING`: troca precisa ser preparada ou confirmada.
- `ROLLOVER_CONFIRMED`: novo mercado confirmado com confianca >= 98%.
- `SOURCE_UNAVAILABLE`: fonte publica necessaria indisponivel.
- `STALE_DATA`: dados publicos antigos demais para decidir.
- `BLOCKED_BY_POLICY`: tentativa dependeria de fonte privada, mutavel ou credencial.
- `MARKET_DISCOVERY_UNCERTAIN`: resultado sem confianca suficiente para decisao automatica.

## 11. Dados que a Descoberta Deve Devolver Futuramente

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
- `discovery_timestamp`.
- `source_timestamps`.
- `confidence_score`.
- `discovery_reason`.
- `rollover_status`.
- `beat_eligibility_status`.

Campos indisponiveis devem ser explicitamente marcados como indisponiveis. O cockpit nao deve inferir mercado confirmado a partir de campos incompletos.

## 12. Criterios para Concluir a 21.2

- Documento `docs/COCKPIT_MARKET_DISCOVERY.md` criado.
- Algoritmo documental de descoberta definido.
- Criterios anti-hardcode definidos.
- Modelo de ciclo/rollover definido.
- Regra de beat por janela correta definida.
- Score de confianca definido com exigencia >= 98%.
- Estados de resultado definidos.
- Dados futuros de retorno definidos.
- `CHECKLIST.md` atualizado.
- `CHANGELOG.md` atualizado.
- Nenhum codigo implementado.
- Nenhuma chamada real executada.
- Nenhuma leitura de `.env`.
- Nenhuma credencial usada.

## 13. Criterios de Bloqueio

Bloquear se:

- Depender de hardcode fixo.
- Depender de credencial.
- Depender de endpoint privado.
- Depender de CLOB `/trades` autenticado.
- Depender de `/data/orders`.
- Depender de User Channel autenticado.
- Exigir `POST`, `DELETE` ou Relayer submit.
- Houver multiplos candidatos sem confianca >= 98% e sem desempate documental seguro.
- Nao for possivel determinar mercado atual.
- Nao for possivel determinar proximo mercado quando rollover for exigido.
- Beat puder ser associado ao mercado errado.
- Token ids antigos puderem sobreviver a expiracao ou rollover.
- Houver divergencia documental entre fontes V2 e interpretacao local.
- A selecao automatica exigir resolver `AUTH-BLOCKER-001` ou `BLOCKER-001`.

## 14. Classificacao de Validacao

- `CONTRATO_LOCAL`: aprovado para esta etapa documental.
- `MOCK_SIMULADO`: permitido em etapa futura para testar candidatos, rollover e beat sem rede.
- `PUBLIC_READ_ONLY`: planejado para etapa futura autorizada.
- `PRIVATE_REAL_BLOCKED`: preservado.
- `MUTABLE_REAL_BLOCKED`: preservado.
- `LIVE_TRADING_BLOCKED`: preservado.

## 15. Proxima Etapa Valida

Apos aprovacao humana explicita da 21.2, a proxima etapa valida e:

`21.3 - Definir coletores publicos ao vivo`.

Essa proxima etapa ainda deve preservar `PUBLIC_READ_ONLY`, nao pode usar credenciais, nao pode usar endpoint privado e nao pode implementar chamada real sem autorizacao explicita do escopo correspondente.
