# COCKPIT OBSERVACIONAL - PONTO DE PARADA DA FASE 21

## 1. Objetivo

Registrar o ponto de parada da Fase 21 apos a definicao documental do Cockpit Observacional PUBLIC_READ_ONLY ao vivo.

Este documento consolida que a Fase 21 definiu escopo visual, descoberta publica de mercado, coletores publicos, modelo de snapshot, camada visual inicial e criterios de validacao visual, mas ainda nao autorizou implementacao.

## 2. Status da Fase 21

Status: concluida documentalmente.

Nivel de validacao:

- `CONTRATO_LOCAL`: aprovado documentalmente.
- `MOCK_SIMULADO`: permitido para etapa futura autorizada.
- `PUBLIC_READ_ONLY`: objetivo da futura implementacao autorizada.
- `PRIVATE_REAL_BLOCKED`: preservado.
- `MUTABLE_REAL_BLOCKED`: preservado.
- `LIVE_TRADING_BLOCKED`: preservado.

## 3. Documentos produzidos

- `docs/COCKPIT_OBSERVACIONAL_SCOPE.md`: escopo visual e dados obrigatorios do cockpit.
- `docs/COCKPIT_MARKET_DISCOVERY.md`: descoberta publica do mercado BTC Up/Down 5min, anti-hardcode, rollover e beat por janela correta.
- `docs/COCKPIT_PUBLIC_COLLECTORS.md`: coletores publicos planejados e contratos de saida.
- `docs/COCKPIT_VISUAL_SNAPSHOT.md`: modelo `CockpitVisualSnapshot` e sub-snapshots.
- `docs/COCKPIT_VISUAL_LAYER.md`: camada visual inicial como TUI/terminal local simples.
- `docs/COCKPIT_VISUAL_VALIDATION.md`: criterios de validacao visual futura.

## 4. Escopo consolidado permitido para etapa futura

A etapa futura de implementacao do cockpit, se autorizada explicitamente, deve permanecer limitada a:

- TUI/terminal local simples.
- Logs estruturados sem segredos.
- Dados publicos Binance.
- Dados publicos Gamma/Polymarket.
- CLOB public orderbook/pricing/time/market params quando aplicavel.
- Market WebSocket publico, se autorizado explicitamente.
- Calculos locais sobre dados publicos.
- `CockpitVisualSnapshot` como fonte unica da visualizacao.

## 5. Escopo consolidado proibido

Permanece proibido:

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
- Alterar feature flags reais.
- Resolver `AUTH-BLOCKER-001`.
- Resolver `BLOCKER-001`.
- Ativar `LIVE_TRADING`.

## 6. Bloqueios preservados

Bloqueios ativos:

- `AUTH-BLOCKER-001`.
- `BLOCKER-001`.
- CLOB privado bloqueado.
- `/data/orders` bloqueado.
- CLOB `/trades` autenticado bloqueado.
- User Channel autenticado bloqueado.
- Private key bloqueada.
- CLOB L2 real bloqueado.
- Ordem real bloqueada.
- Cancelamento real bloqueado.
- Relayer submit bloqueado.
- `LIVE_TRADING` bloqueado.

## 7. Decisao de parada

A Fase 21 para neste ponto.

Nenhum codigo de cockpit deve ser implementado sem nova autorizacao humana explicita.

Nenhum coletor real deve ser criado sem nova autorizacao humana explicita.

Nenhuma chamada HTTP/WebSocket deve ser feita sem nova autorizacao humana explicita.

Nenhuma credencial, `.env`, private key, CLOB privado, chamada mutavel, ordem real, cancelamento real ou `LIVE_TRADING` deve ser usada.

## 8. Proximo passo valido

O proximo passo valido depende de autorizacao humana explicita.

Opcao documentalmente preparada:

```txt
Implementar a primeira versao do cockpit observacional PUBLIC_READ_ONLY como TUI/terminal local simples.
```

Essa opcao deve iniciar uma nova etapa/fase antes de codigo, com escopo limitado, criterio de pronto, bloqueios preservados e sem acesso privado/mutavel.

## 9. Criterios para reabrir trabalho

Antes de qualquer implementacao futura, confirmar:

- fase/etapa autorizada;
- arquivos que serao alterados;
- se havera ou nao codigo;
- se havera ou nao chamada publica real;
- se havera ou nao WebSocket publico;
- confirmacao de que `.env`, credenciais, private key, CLOB privado, chamadas mutaveis e `LIVE_TRADING` continuam fora do escopo.
