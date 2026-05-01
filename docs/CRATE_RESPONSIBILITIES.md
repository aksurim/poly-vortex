# Crate Responsibilities - Poly-Vortex

## Objetivo
Definir fronteiras estruturais entre crates antes de qualquer implementacao funcional.

Este documento nao autoriza integracao Polymarket, envio de ordens, uso de credenciais,
WebSocket real, heartbeat definitivo ou LIVE_TRADING.

## Regras Globais
- `vortex-core` nao decide e nao executa ordens.
- `decision-engine` nao executa ordens e nao acessa credenciais.
- `risk-engine` nao executa ordens e nao acessa credenciais.
- `execution-engine` nao decide entrada de mercado.
- `vortex-shared` nao pode depender de crates de aplicacao.
- `vortex-bot` coordena crates, mas nao deve conter calculos de decisao, regras de risco ou detalhes de protocolo quando estes tiverem crate dedicado.
- Nenhum crate deve assumir sucesso de API, WebSocket, ordem, fill, saldo ou estado local.
- Qualquer funcionalidade dependente de heartbeat CLOB permanece bloqueada por `BLOCKER-001`.

## Dependencias Permitidas
- `vortex-shared`: sem dependencia interna.
- `decision-engine`: pode depender de `vortex-shared`.
- `risk-engine`: pode depender de `vortex-shared`.
- `execution-engine`: pode depender de `vortex-shared`.
- `vortex-core`: pode depender de `vortex-shared`.
- `vortex-bot`: pode depender de `vortex-shared`, `decision-engine`, `risk-engine` e `execution-engine`.

## Dependencias Proibidas
- `vortex-shared` depender de qualquer crate do workspace.
- `vortex-core` depender de `decision-engine`, `risk-engine`, `execution-engine` ou `vortex-bot`.
- `decision-engine` depender de `execution-engine`.
- `risk-engine` depender de `execution-engine`.
- `execution-engine` depender de `decision-engine`, `risk-engine` ou `vortex-bot`.
- Qualquer dependencia circular.

## vortex-core
Responsavel por ingestao, normalizacao e broadcast de dados de mercado.

Pode:
- Receber dados externos quando a fase correspondente for autorizada.
- Normalizar eventos de mercado para tipos compartilhados.
- Distribuir dados para bots.

Nao pode:
- Calcular decisao de entrada.
- Executar, assinar, cancelar ou reconciliar ordens.
- Acessar credenciais de trading.
- Conter logica especifica de risco.

## vortex-bot
Responsavel por coordenar o ciclo autonomo de uma instancia de bot.

Pode:
- Orquestrar estado do bot.
- Chamar decision-engine, risk-engine e execution-engine quando as fases correspondentes forem autorizadas.
- Aplicar gates de modo operacional, feature flags e estado.

Nao pode:
- Ignorar rejeicoes do risk-engine.
- Enviar ordens diretamente sem passar pelo execution-engine.
- Concentrar calculos que pertencem ao decision-engine.
- Concentrar limites de risco que pertencem ao risk-engine.

## vortex-shared
Responsavel por tipos, contratos internos e utilitarios compartilhados.

Pode:
- Definir tipos comuns.
- Definir contratos internos neutros.
- Conter calculos compartilhados quando nao pertencerem claramente a um engine especifico.

Nao pode:
- Acessar rede.
- Acessar banco.
- Acessar credenciais.
- Depender de crates de aplicacao.

## decision-engine
Responsavel por produzir sinais de decisao local.

Pode:
- Calcular OFI, CVD, delta e volatilidade quando a fase correspondente for autorizada.
- Produzir uma saida de sinal ou rejeicao de sinal.

Nao pode:
- Executar ordens.
- Consultar credenciais.
- Consultar saldo real.
- Alterar estado operacional diretamente.

## execution-engine
Responsavel pelo caminho de execucao quando autorizado por fases futuras.

Pode:
- Validar payloads de ordem em dry-run quando a fase correspondente for autorizada.
- Encapsular assinatura, envio, timeout, cancelamento e reconciliacao quando autorizados.

Nao pode:
- Enviar ordem real sem `ENABLE_LIVE_TRADING=true`, `ENABLE_REAL_ORDERS=true`, read-only aprovado, dry-run aprovado e autorizacao formal.
- Implementar HeartbeatService definitivo enquanto `BLOCKER-001` estiver ativo.
- Decidir entrada de mercado.
- Ignorar retorno do risk-engine ou gates do vortex-bot.

## risk-engine
Responsavel por limites, circuit breakers e bloqueios de seguranca.

Pode:
- Avaliar limites de exposicao, perda diaria, numero de trades e latencia.
- Produzir aprovacao, rejeicao ou bloqueio operacional.

Nao pode:
- Executar ordens.
- Acessar credenciais.
- Assumir posicao real sem reconciliacao autorizada.
- Ser contornado por `vortex-bot` ou `execution-engine`.

## Criterio de Validacao
- Workspace deve compilar com `cargo check`.
- Nenhuma dependencia circular pode existir.
- Nenhuma dependencia interna deve violar as regras acima.
- Nenhuma logica de negocio, integracao funcional ou chamada mutavel externa deve ser introduzida nesta etapa.
