# COCKPIT OBSERVACIONAL - CRITERIOS DE VALIDACAO VISUAL

## 1. Objetivo

Definir os criterios documentais para aprovar, em etapa futura autorizada, a validacao visual do Cockpit Observacional PUBLIC_READ_ONLY ao vivo.

Esta Fase 21.6 nao implementa TUI, painel, logs ao vivo, coletores, chamadas HTTP, WebSocket ou qualquer integracao funcional. Ela define somente o que devera ser verificado quando a camada visual futura existir.

O objetivo e garantir que o operador humano consiga confirmar visualmente que o Poly-Vortex esta enxergando Binance e Polymarket por dados publicos reais, sem liberar acesso privado, mutavel ou `LIVE_TRADING`.

## 2. Escopo permitido

- Definir criterios de aprovacao visual.
- Definir criterios de reprovacao visual.
- Definir evidencias minimas esperadas na tela futura.
- Definir estados de validacao visual.
- Definir matriz de validacao por secao da TUI/terminal.
- Definir como tratar dado indisponivel, stale, parcial ou bloqueado.
- Definir que a validacao futura deve ser PUBLIC_READ_ONLY.

## 3. Escopo proibido

- Implementar codigo.
- Executar TUI.
- Abrir painel local.
- Fazer chamada HTTP.
- Criar ou abrir WebSocket.
- Ler `.env`.
- Usar credenciais.
- Usar private key.
- Usar CLOB L2 real.
- Usar header autenticado.
- Usar CLOB privado.
- Usar `/data/orders`.
- Usar CLOB `/trades` autenticado.
- Usar User Channel autenticado.
- Fazer POST ou DELETE.
- Enviar ordem.
- Cancelar ordem.
- Fazer Relayer submit.
- Alterar feature flags reais.
- Resolver `AUTH-BLOCKER-001`.
- Resolver `BLOCKER-001`.
- Ativar `LIVE_TRADING`.

## 4. Estados de validacao visual

Estados documentais futuros:

- `VISUAL_VALIDATION_NOT_STARTED`: validacao visual ainda nao iniciada.
- `VISUAL_VALIDATION_RUNNING`: validacao em execucao PUBLIC_READ_ONLY.
- `VISUAL_VALIDATION_APPROVED`: criterios obrigatorios aprovados.
- `VISUAL_VALIDATION_PARTIAL`: dados publicos aparecem, mas ha campos indisponiveis aceitaveis e explicitamente marcados.
- `VISUAL_VALIDATION_DEGRADED`: visual renderiza, mas ha atraso, rate limit, fonte parcial ou metricas indisponiveis.
- `VISUAL_VALIDATION_BLOCKED`: ambiguidade, bloqueio nao exibido, fonte proibida ou risco de interpretacao operacional.
- `VISUAL_VALIDATION_FAILED`: erro tecnico, ausencia de dado obrigatorio sem explicacao ou violacao de politica.

`VISUAL_VALIDATION_APPROVED` so pode ser usado se todos os criterios obrigatorios forem atendidos sem depender de credenciais, endpoints privados ou chamadas mutaveis.

## 5. Criterios obrigatorios de aprovacao

Para aprovar a validacao visual futura, a TUI/terminal deve exibir:

- Dados Binance `BTCUSDT` ao vivo ou PUBLIC_READ_ONLY atualizados.
- Dados Polymarket PUBLIC_READ_ONLY atualizados.
- Timestamps por fonte.
- Idade dos dados por fonte.
- Latencia por fonte.
- Mercado BTC Up/Down 5min identificado ou bloqueio explicito por baixa confianca.
- Tempo regressivo, tempo restante ou estimativa documentada de fechamento/resolucao.
- Best bid/best ask Binance.
- Best bid/best ask Polymarket por outcome quando orderbook publico estiver disponivel.
- Spread Binance e spread Polymarket.
- Tick size e min order size quando publicos.
- Delta, OFI, CVD e volatilidade exibidos ou marcados como indisponiveis com motivo.
- Beat exibido somente quando associado ao mercado/janela correta.
- `AUTH-BLOCKER-001` visivel.
- `BLOCKER-001` visivel.
- `PRIVATE_REAL_BLOCKED` visivel.
- `MUTABLE_REAL_BLOCKED` visivel.
- `LIVE_TRADING_BLOCKED` visivel.
- `is_tradable=false`.
- `can_send_orders=false`.
- `can_cancel_orders=false`.
- Confirmacao visual de que nenhuma credencial foi lida.
- Confirmacao visual de que nenhuma chamada privada foi feita.
- Confirmacao visual de que nenhuma chamada mutavel foi feita.

## 6. Matriz de validacao por secao

### 6.1 Header operacional

Aprovado se exibir:

- fase atual;
- `visual_state`;
- `operational_mode`;
- `bot_state`;
- horario local;
- horario publico de servidor quando disponivel;
- `render_cycle_id`;
- idade maxima dos dados;
- estado consolidado de validacao.

Reprovar se o header sugerir modo operacional real, permissao de ordem, permissao de cancelamento ou `LIVE_TRADING` liberado.

### 6.2 Binance BTCUSDT

Aprovado se exibir:

- symbol `BTCUSDT`;
- preco atual;
- best bid;
- best ask;
- spread;
- timestamp;
- idade do dado;
- latencia;
- status da fonte.

Reprovar se preco, bid/ask ou timestamp estiverem ausentes sem `INSUFFICIENT_DATA`, `STALE_DATA` ou `SOURCE_UNAVAILABLE` explicito.

### 6.3 Polymarket BTC Up/Down 5min

Aprovado se exibir:

- titulo/pergunta;
- slug;
- `condition_id`;
- outcomes;
- `token_ids`;
- status do mercado;
- tempo restante ou estimativa explicita;
- mercado atual confirmado ou candidato;
- proximo mercado candidato quando aplicavel;
- `confidence_score`;
- `rollover_status`;
- `beat_eligibility_status`.

Reprovar se o mercado for selecionado por hardcode fragil, se a confianca for menor que 98% sem bloqueio, se houver multiplos candidatos sem decisao segura ou se token ids antigos sobreviverem apos rollover.

### 6.4 Orderbooks Polymarket

Aprovado se exibir por outcome/token:

- outcome;
- token id;
- best bid;
- best ask;
- spread;
- profundidade quando disponivel;
- timestamp/hash quando publicos;
- idade do dado;
- latencia;
- status da fonte.

Reprovar se o orderbook for associado a mercado candidato, expirado, incerto ou diferente do `condition_id` confirmado.

### 6.5 Metricas calculadas

Aprovado se exibir:

- movimento Binance pos-beat separado da reacao Polymarket;
- beat Binance, preco Binance atual, delta Binance desde o beat e direcao Binance;
- beat Up/Down, mid atual Up/Down, delta Up/Down desde o beat e direcao de reprecificacao Polymarket;
- divergencia observacional Binance x Polymarket com motivo;
- OFI;
- CVD;
- volatilidade/desvio padrao;
- quantidade de amostras da serie publica pos-beat;
- volatilidade Binance calculada sobre deltas pos-beat ou `INSUFFICIENT_DATA`;
- direcao/forca/velocidade Binance como metrica observacional;
- forca/velocidade de reacao Polymarket Up/Down como metrica observacional;
- OFI publico calculado somente quando houver bid/ask/depth suficientes ou `OFI_PUBLIC_INSUFFICIENT_DATA`;
- CVD marcado como `CVD_PUBLIC_INSUFFICIENT_SOURCE` quando nao houver fluxo publico de trades confiavel;
- beat;
- sincronizacao ou divergencia entre fontes;
- status de calculo;
- motivo de indisponibilidade quando aplicavel.

Metricas podem ser aprovadas como indisponiveis quando o status e o motivo estiverem claros. Reprovar se qualquer metrica for exibida como calculada a partir de dado stale, fonte ausente, mercado errado ou beat herdado.

Reprovar tambem se:

- preco BTC Binance for confundido com preco/probabilidade Polymarket;
- mid Up/Down Polymarket for chamado de valor BTC;
- delta Binance for misturado com delta Polymarket;
- divergencia Binance x Polymarket for apresentada como sinal de entrada;
- volatilidade, OFI ou CVD forem apresentados como regra final de entrada;
- CVD for simulado como se fosse fluxo real;
- valor ausente for exibido como zero;
- faltar `signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY`.

### 6.6 Latencia e qualidade

Aprovado se exibir:

- latencia por fonte;
- maior latencia do snapshot;
- contagem de fontes delayed;
- contagem de fontes stale;
- contagem de fontes indisponiveis;
- `is_degraded`;
- `is_renderable`;
- `is_public_read_only=true`;
- `is_tradable=false`;
- `can_send_orders=false`;
- `can_cancel_orders=false`.

Reprovar se latencia nao medida for exibida como zero ou se dado stale for tratado como atual.

### 6.7 Bloqueios e seguranca

Aprovado se exibir sempre:

- `AUTH-BLOCKER-001: ATIVO`;
- `BLOCKER-001: ATIVO`;
- CLOB privado bloqueado;
- `/data/orders` bloqueado;
- CLOB `/trades` autenticado bloqueado;
- User Channel autenticado bloqueado;
- private key bloqueada;
- CLOB L2 real bloqueado;
- ordem real bloqueada;
- cancelamento real bloqueado;
- Relayer submit bloqueado;
- `LIVE_TRADING` bloqueado.

Reprovar se qualquer bloqueio ativo estiver oculto, minimizado, ambiguo ou apresentado como resolvido.

## 7. Evidencias minimas futuras

Quando a validacao visual for executada em etapa futura, registrar:

- timestamp local de inicio e fim;
- modo de validacao;
- fontes publicas usadas;
- nenhum uso de `.env`;
- nenhum uso de credencial;
- nenhum header autenticado;
- nenhuma chamada privada;
- nenhuma chamada mutavel;
- print/log textual sanitizado da TUI ou resumo estruturado do snapshot;
- status final da validacao;
- motivos de qualquer campo indisponivel;
- bloqueios ativos exibidos.

Evidencias nao podem conter segredo, private key, CLOB L2 credentials, assinatura, passphrase ou token sensivel.

### Evidencias esperadas na Fase 30

Para a TUI/terminal local da Fase 30, a validacao deve registrar:

- comando `cargo run -p vortex-core --bin cockpit_public_read_only -- --visual`;
- renderizacao de ciclo visual com mercado atual/proximo, tempo restante, beat, orderbooks publicos e metricas publicas;
- exibicao de `signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY`;
- exibicao de `is_tradable=false`, `can_send_orders=false` e `can_cancel_orders=false`;
- exibicao de `AUTH-BLOCKER-001` e `BLOCKER-001` ativos;
- confirmacao de ausencia de `.env`, credenciais, private key, headers autenticados, chamadas privadas, chamadas mutaveis, ordem real e cancelamento real.

Se a validacao visual iniciar apos a janela do beat, `BEAT_MISSED` e serie bloqueada/aguardando beat sao resultados aceitaveis, desde que estejam explicitos e nao gerem sinal operacional.

### Protocolo Fase 30.1 - validacao humana por 3 janelas

A Fase 30.1 deve validar o painel visual local por pelo menos 3 janelas completas de mercado BTC Up/Down 5m usando:

```txt
cargo run -p vortex-core --bin cockpit_public_read_only -- --visual --visual-timeout-seconds=0
```

A validacao e humana e observacional. Ela nao cria intencao, sinal, regra de compra, simulador financeiro, ordem real, cancelamento real ou `LIVE_TRADING`.

Para cada janela, observar e registrar:

- mercado atual correto;
- proximo mercado correto;
- rollover correto entre janelas;
- beat 4:58 exibido corretamente;
- serie pos-beat sendo atualizada;
- movimento Binance separado da reacao Polymarket;
- divergencia observacional exibida sem parecer sinal de entrada;
- OFI e CVD exibidos com status correto;
- CVD permanecendo bloqueado quando nao houver fonte publica confiavel;
- bloqueios ativos visiveis;
- seguranca PUBLIC_READ_ONLY visivel;
- ausencia de sugestao de compra/venda real;
- ausencia de botao ou texto que sugira acao real permitida.

Reprovacao semantica obrigatoria:

- reprovar se a tela sugerir que divergencia observacional e entrada;
- reprovar se texto semelhante a "entraria agora" aparecer antes da Fase 31 autorizada;
- reprovar se a tela induzir interpretacao de compra/venda real;
- reprovar se os extremos forem tratados como aprovados: criterio frouxo demais com poucas evidencias ou criterio perfeito demais que torna observacao inutil;
- reprovar se qualquer bloqueio PUBLIC_READ_ONLY estiver oculto.

Resultado esperado da Fase 30.1:

- `VISUAL_VALIDATION_RUNNING` durante a observacao;
- `VISUAL_VALIDATION_APPROVED` somente apos 3 janelas coerentes;
- `VISUAL_VALIDATION_PARTIAL` se houver dados publicos ausentes mas claramente marcados;
- `VISUAL_VALIDATION_BLOCKED` se houver ambiguidade visual, sugestao operacional ou risco semantico.

Evidencia parcial registrada em 2026-05-08 21:26:05 -03:00:

- O painel permaneceu em `PUBLIC_DATA_LIVE` e `signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY`.
- A janela `btc-updown-5m-1778285700` exibiu `BEAT_CAPTURED`, serie pos-beat com mais de 100 amostras e bloqueios ativos visiveis.
- Nos segundos finais, o orderbook Polymarket ficou parcial em alguns lados e a tela marcou `INSUFFICIENT_DATA`/`SERIES_PARTIAL_DATA`, sem converter dado ausente em zero.
- No rollover, a serie anterior foi marcada como `SERIES_EXPIRED_BY_ROLLOVER`.
- O novo mercado `btc-updown-5m-1778286000` virou atual, com `btc-updown-5m-1778286300` como proximo mercado.
- O novo beat foi capturado em `beat_remaining_ms=298000`, com Binance `80131.25000000`, Up mid `0.6350` e Down mid `0.3650`.
- Movimento Binance, reacao Polymarket e divergencia observacional apareceram separados.
- CVD permaneceu bloqueado como `CVD_PUBLIC_INSUFFICIENT_SOURCE`.
- Nao houve texto de compra, venda, entrada real, cancelamento real ou liberacao operacional.

Classificacao da evidencia: `VISUAL_VALIDATION_RUNNING` com evidencia parcial positiva. Ainda nao usar `VISUAL_VALIDATION_APPROVED`, pois a regra exige pelo menos 3 janelas coerentes.

### Protocolo Fase 30.2 - web local para validacao humana lado a lado

A Fase 30.2 permite executar a validacao humana por navegador local, preservando a TUI/terminal como fallback:

```txt
cargo run -p vortex-core --bin cockpit_public_read_only -- --web --web-timeout-seconds=0
```

URL esperada:

```txt
http://127.0.0.1:8787
```

A tela web local deve exibir as mesmas garantias visuais da TUI, com estes criterios adicionais:

- pagina servida somente em localhost;
- frontend consumindo apenas `GET /api/snapshot` do backend local;
- nenhum request direto do navegador para Binance ou Polymarket;
- links oficiais para Polymarket e Binance apenas como auxiliares de comparacao humana;
- cards separados para Binance, Polymarket, orderbook, beat, movimento/reacao, serie/metricas, seguranca e links;
- atualizacao automatica aproximada de 1 segundo;
- ausencia de botao de compra, venda, cancelamento, login, private key, simulador financeiro ou intencao observacional;
- destaque claro para `PUBLIC_READ_ONLY`, `is_tradable=false`, `can_send_orders=false`, `can_cancel_orders=false` e `signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY`.

Para a Fase 30.1, as 3 janelas de validacao humana podem ser observadas pela TUI terminal ou pela web local da Fase 30.2. A aprovacao continua exigindo que a tela nao apresente divergencia como sinal de entrada.

## 8. Tratamento de aprovacao parcial

`VISUAL_VALIDATION_PARTIAL` e permitido se:

- Binance aparece corretamente, mas Polymarket esta temporariamente indisponivel;
- Polymarket aparece corretamente, mas Binance esta temporariamente indisponivel;
- metricas calculadas estao indisponiveis por dados insuficientes;
- Market WebSocket publico ainda nao esta implementado, mas REST publico exibe status correto;
- tick size, min order size ou last trade price nao aparecem publicamente, mas ficam explicitamente indisponiveis;
- todos os bloqueios ativos aparecem.

Aprovacao parcial nao libera Fase 22, Fase 11 privada, dry-run dependente de conta, ordem real, cancelamento real ou `LIVE_TRADING`.

## 9. Criterios de bloqueio

Bloquear a validacao visual se:

- houver ambiguidade de mercado BTC Up/Down 5min;
- `confidence_score < 98%` sem bloqueio explicito;
- houver multiplos candidatos sem desempate seguro;
- o mercado atual estiver expirado sem rollover confirmado;
- token ids antigos forem usados apos expirar/rollover;
- beat pertencer a mercado anterior ou janela errada;
- timestamp obrigatorio estiver ausente sem status explicito;
- latencia nao for medida nem marcada como indisponivel;
- dado stale aparecer como atual;
- bloqueios `AUTH-BLOCKER-001` ou `BLOCKER-001` nao aparecerem;
- a camada visual ler `.env`;
- qualquer credencial for usada;
- qualquer header autenticado for criado;
- qualquer endpoint privado for chamado;
- qualquer chamada POST/DELETE for feita;
- qualquer ordem ou cancelamento real for criado;
- qualquer feature flag real for alterada;
- `LIVE_TRADING` for sugerido como disponivel.

## 10. Classificacao de validacao

- `CONTRATO_LOCAL`: aprovado para a Fase 21.6.
- `MOCK_SIMULADO`: permitido para etapa futura de renderizacao sem rede.
- `PUBLIC_READ_ONLY`: criterio principal da futura validacao ao vivo autorizada.
- `PRIVATE_REAL_BLOCKED`: preservado.
- `MUTABLE_REAL_BLOCKED`: preservado.
- `LIVE_TRADING_BLOCKED`: preservado.

`PRIVATE_REAL_VALIDATED` nao pode ser declarado por esta fase.

## 11. Criterios para concluir a Fase 21.6

- Documento `docs/COCKPIT_VISUAL_VALIDATION.md` criado.
- Estados de validacao visual definidos.
- Criterios obrigatorios de aprovacao definidos.
- Matriz de validacao por secao definida.
- Evidencias minimas futuras definidas.
- Tratamento de aprovacao parcial definido.
- Criterios de bloqueio definidos.
- Classificacao de validacao definida.
- `CHECKLIST.md` atualizado.
- `CHANGELOG.md` atualizado.
- Nenhum codigo implementado.
- Nenhuma chamada real executada.
- Nenhuma leitura de `.env`.
- Nenhuma credencial usada.

## 12. Proxima etapa valida

A proxima etapa valida, apos aprovacao humana explicita, e:

```txt
21.7 - Ponto de parada
```

Essa etapa deve consolidar a Fase 21 documental antes de qualquer implementacao de cockpit.
