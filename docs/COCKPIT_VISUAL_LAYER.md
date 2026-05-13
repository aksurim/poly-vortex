# COCKPIT OBSERVACIONAL - CAMADA VISUAL INICIAL

## 1. Objetivo

Definir a abordagem inicial da camada visual do Cockpit Observacional PUBLIC_READ_ONLY ao vivo.

Esta etapa escolhe como o `CockpitVisualSnapshot` sera apresentado ao operador humano em etapa futura autorizada. Ela nao implementa TUI, painel, servidor local, coletores, chamadas HTTP, WebSocket ou qualquer integracao funcional.

O objetivo e comecar por uma superficie simples, confiavel e auditavel, capaz de mostrar dados publicos, status de fontes, latencias, bloqueios e indisponibilidades sem sugerir permissao operacional.

## 2. Decisao de abordagem inicial

A abordagem inicial aprovada documentalmente para implementacao futura e:

```txt
TUI/terminal local simples, somente leitura, orientado por CockpitVisualSnapshot.
```

Justificativa:

- Mantem a primeira visualizacao proxima do ambiente operacional Rust.
- Evita complexidade prematura de frontend, servidor web, sessao de navegador ou estado distribuido.
- Facilita validacao rapida de snapshots, timestamps, latencias e bloqueios ativos.
- Reduz risco de confundir observabilidade com comando operacional.
- Permite evoluir depois para painel local simples sem alterar o contrato de snapshot.

Logs estruturados ao vivo permanecem permitidos como apoio ou fallback. Painel local simples permanece permitido em fase futura, apos a TUI/visual simples provar que o snapshot e coerente.

### Implementacao Fase 30

A Fase 30 implementa a primeira superficie visual como TUI/terminal local simples no proprio binario Rust:

```txt
cargo run -p vortex-core --bin cockpit_public_read_only -- --visual
```

Essa implementacao:

- consome somente snapshots PUBLIC_READ_ONLY ja produzidos pelo cockpit;
- nao cria servidor web;
- nao abre navegador;
- nao adiciona botoes de ordem ou cancelamento;
- nao acessa `.env`, credenciais, private key, CLOB privado ou endpoint mutavel;
- exibe `signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY` e os bloqueios ativos em todos os ciclos.

Por padrao, `--visual` encerra apos timeout local documentado de 90 segundos para validacao controlada. Para observacao continua manual, usar:

```txt
cargo run -p vortex-core --bin cockpit_public_read_only -- --visual --visual-timeout-seconds=0
```

### Implementacao Fase 30.2

A Fase 30.2 adiciona uma segunda superficie visual provisoria: web local simples PUBLIC_READ_ONLY, servida pelo proprio binario Rust em `127.0.0.1`.

```txt
cargo run -p vortex-core --bin cockpit_public_read_only -- --web
```

Para observacao continua manual:

```txt
cargo run -p vortex-core --bin cockpit_public_read_only -- --web --web-timeout-seconds=0
```

Essa implementacao:

- usa servidor HTTP local minimo baseado em `std::net`;
- expoe `GET /` para a pagina local e `GET /api/snapshot` para o snapshot JSON;
- nao aceita POST/DELETE como fluxo valido;
- nao faz a tela chamar Binance ou Polymarket diretamente;
- mantem o backend do cockpit como unica fonte de coleta PUBLIC_READ_ONLY;
- exibe links auxiliares para Polymarket e Binance oficiais apenas para comparacao manual no navegador;
- nao adiciona login, private key, credenciais, botao de compra, botao de venda, botao de cancelamento, sinal operacional, intencao observacional ou simulador financeiro.

A TUI/terminal continua valida e preservada. A web local passa a ser a superficie recomendada para validacao humana lado a lado com plataformas oficiais, porque melhora legibilidade e comparacao visual sem alterar o contrato PUBLIC_READ_ONLY.

## 3. Escopo permitido

- Definir layout documental da TUI/terminal.
- Definir secoes visuais obrigatorias.
- Definir estados visuais por painel/secao.
- Definir mensagens de bloqueio e seguranca.
- Definir comportamento para dado ausente, stale, parcial ou bloqueado.
- Definir que a entrada visual futura sera somente `CockpitVisualSnapshot`.
- Definir que comandos interativos futuros, se existirem, serao limitados a navegacao visual, pausa de renderizacao, limpeza de tela e alternancia de detalhe.

## 4. Escopo proibido

- Implementar codigo.
- Abrir terminal interativo real.
- Criar servidor local.
- Criar frontend.
- Fazer chamada HTTP.
- Criar WebSocket.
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

## 5. Fonte unica da visualizacao

A camada visual futura deve consumir somente:

```txt
CockpitVisualSnapshot
```

A camada visual nao deve:

- chamar API diretamente;
- abrir WebSocket diretamente;
- decidir mercado;
- calcular metricas de negocio fora do snapshot;
- corrigir dado incompleto;
- acessar configuracao sensivel;
- alterar estado operacional real.

Se um campo necessario nao estiver no snapshot, a visualizacao deve mostrar `INSUFFICIENT_DATA` ou equivalente, nao buscar o dado por conta propria.

## 6. Layout visual inicial

O layout documental inicial deve ser dividido em secoes fixas:

### 6.1 Header operacional

Campos:

- nome do sistema: `Poly-Vortex`;
- fase: `FASE 21 - COCKPIT OBSERVACIONAL`;
- `visual_state`;
- `operational_mode`;
- `bot_state`;
- horario local;
- horario publico de servidor quando disponivel;
- `render_cycle_id`;
- idade maxima dos dados do snapshot.

### 6.2 Binance BTCUSDT

Campos:

- preco atual;
- best bid;
- best ask;
- spread;
- timestamp da fonte;
- idade do dado;
- latencia;
- status da fonte.

### 6.3 Polymarket BTC Up/Down 5min

Campos:

- titulo/pergunta;
- slug;
- `condition_id`;
- outcomes;
- `token_ids`;
- status do mercado;
- tempo restante;
- mercado atual confirmado ou candidato;
- proximo mercado candidato;
- `confidence_score`;
- `rollover_status`;
- `beat_eligibility_status`.

### 6.4 Orderbooks Polymarket

Exibir por outcome/token:

- outcome;
- token id abreviado para visualizacao;
- best bid;
- best ask;
- spread;
- profundidade;
- timestamp/hash quando publicos;
- idade do dado;
- latencia;
- status da fonte.

### 6.5 Metricas calculadas

Campos:

- movimento Binance pos-beat:
  - beat Binance;
  - preco Binance atual;
  - delta Binance desde o beat;
  - direcao Binance desde o beat (`UP`, `DOWN`, `FLAT` ou `INSUFFICIENT_DATA`);
- reacao Polymarket pos-beat:
  - beat Up/Down mid;
  - mid atual Up/Down;
  - delta Up/Down desde o beat;
  - direcao de reprecificacao Polymarket (`UP_REPRICED`, `DOWN_REPRICED`, `MIXED`, `FLAT` ou `INSUFFICIENT_DATA`);
- divergencia observacional Binance x Polymarket:
  - magnitude do movimento Binance;
  - magnitude da reacao Up/Down;
  - `divergence_status`;
  - `divergence_reason`;
- OFI;
- CVD;
- volatilidade/desvio padrao;
- metricas publicas da serie pos-beat:
  - quantidade de amostras;
  - volatilidade Binance;
  - direcao predominante Binance;
  - velocidade Binance;
  - forca/velocidade de reacao Up/Down;
  - atraso visual Polymarket;
  - OFI publico observacional quando houver bid/ask/depth suficientes;
  - CVD bloqueado quando nao houver fonte publica confiavel de fluxo de trades;
- beat;
- sincronizacao entre fontes;
- status de calculo;
- motivo de indisponibilidade quando aplicavel.

O layout deve separar visualmente preco BTC Binance dos precos probabilisticos dos outcomes Polymarket. Mid Up/Down nao pode ser rotulado como valor BTC da Polymarket.

A divergencia deve aparecer como observacional e sempre acompanhada de `signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY`.

Metricas publicas de serie nao podem ser renderizadas como recomendacao de entrada, direcao de trade, probabilidade de lucro ou autorizacao operacional.

### 6.6 Latencia e qualidade

Campos:

- latencia por fonte;
- maior latencia observada no snapshot;
- quantidade de fontes delayed;
- quantidade de fontes stale;
- quantidade de fontes indisponiveis;
- `is_degraded`;
- `is_renderable`;
- `is_public_read_only`;
- `is_tradable=false`;
- `can_send_orders=false`;
- `can_cancel_orders=false`.

### 6.7 Bloqueios e seguranca

Exibir sempre:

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

Essa secao deve permanecer visivel mesmo quando outras fontes estiverem indisponiveis.

## 7. Estados visuais por secao

Cada secao deve conseguir renderizar:

- `OK`: dados suficientes e atuais.
- `DELAYED`: dados recebidos com atraso relevante.
- `STALE_DATA`: dados antigos demais.
- `INSUFFICIENT_DATA`: campos obrigatorios ausentes.
- `SOURCE_UNAVAILABLE`: fonte indisponivel.
- `RATE_LIMITED`: limite publico atingido ou provavel.
- `ERROR`: falha tecnica tratada.
- `BLOCKED_BY_POLICY`: dado proibido, privado, mutavel ou dependente de credencial.

O estado consolidado da tela deve seguir o estado mais restritivo quando houver conflito entre secoes.

## 8. Comandos visuais futuros permitidos

Se a TUI futura tiver interacao, os comandos permitidos inicialmente sao apenas:

- pausar/retomar renderizacao local;
- alternar visao resumida/detalhada;
- limpar mensagens visuais locais;
- sair da TUI;
- congelar ultimo snapshot para inspecao visual.

Comandos proibidos:

- enviar ordem;
- cancelar ordem;
- alterar modo operacional;
- alterar feature flag;
- ler segredo;
- testar credencial;
- resolver bloqueio;
- abrir endpoint privado;
- iniciar `LIVE_TRADING`.

## 9. Tratamento de dados ausentes e stale

- Campo ausente deve ser exibido como indisponivel.
- Campo stale deve ser exibido como stale.
- Ultimo snapshot valido pode ser mostrado apenas com alerta de stale.
- Valor numerico desconhecido nao deve ser exibido como zero.
- Fonte bloqueada por politica deve ser exibida como bloqueada, nao como erro tecnico.
- Ausencia de dado privado nao deve gerar tentativa de consulta privada.

## 10. Segurança visual e logs

- Nenhuma tela pode exibir segredo.
- Nenhuma tela pode exibir private key.
- Nenhuma tela pode exibir CLOB L2 credentials.
- Nenhuma tela pode exibir header autenticado.
- Nenhuma tela pode registrar `.env`.
- Logs da camada visual devem ser derivados do snapshot e passar por redaction defensiva.
- IDs longos, como token ids, podem ser abreviados visualmente, mas o snapshot original deve preservar o valor publico completo em etapa futura.

## 11. Evolucao futura permitida

Apos a TUI/terminal simples ser aprovada, a camada visual pode evoluir para:

- painel local simples somente leitura;
- logs estruturados mais ricos;
- exportacao local de snapshots publicos;
- visao historica local de snapshots publicos.

Qualquer evolucao deve preservar o contrato `CockpitVisualSnapshot` e os bloqueios ativos.

## 12. Criterios para concluir a Fase 21.5

- Documento `docs/COCKPIT_VISUAL_LAYER.md` criado.
- Abordagem inicial definida como TUI/terminal local simples somente leitura.
- Logs estruturados definidos como apoio/fallback.
- Painel local simples reservado para etapa futura.
- Layout visual inicial definido.
- Secoes obrigatorias definidas.
- Estados por secao definidos.
- Comandos futuros permitidos/proibidos definidos.
- Regras de seguranca visual definidas.
- `CHECKLIST.md` atualizado.
- `CHANGELOG.md` atualizado.
- Nenhum codigo implementado.
- Nenhuma chamada real executada.
- Nenhuma leitura de `.env`.
- Nenhuma credencial usada.

## 13. Criterios de bloqueio

Bloquear se a camada visual exigir:

- codigo nesta etapa;
- credencial;
- private key;
- CLOB L2;
- endpoint privado;
- `/data/orders`;
- `/trades` autenticado;
- User Channel autenticado;
- POST ou DELETE;
- Relayer submit;
- ordem real;
- cancelamento real;
- alteracao de feature flags reais;
- remocao de `AUTH-BLOCKER-001`;
- remocao de `BLOCKER-001`;
- `LIVE_TRADING`.

Tambem bloquear se a tela puder ocultar bloqueios ativos ou sugerir que observacao publica equivale a permissao operacional.

## 14. Classificacao de validacao

- `CONTRATO_LOCAL`: aprovado para a Fase 21.5.
- `MOCK_SIMULADO`: permitido para testar renderizacao futura.
- `PUBLIC_READ_ONLY`: planejado para implementacao futura autorizada.
- `PRIVATE_REAL_BLOCKED`: preservado.
- `MUTABLE_REAL_BLOCKED`: preservado.
- `LIVE_TRADING_BLOCKED`: preservado.

## 15. Proxima etapa valida

A proxima etapa valida, apos aprovacao humana explicita, e:

```txt
21.6 - Definir criterios de validacao visual
```

Essa etapa deve continuar sem codigo, sem credenciais, sem CLOB privado, sem chamadas mutaveis e sem `LIVE_TRADING`, salvo autorizacao futura explicita diferente no checklist.
