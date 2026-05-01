# Build, Lint and Format - Poly-Vortex

## Objetivo
Definir os comandos minimos de verificacao local para o workspace Rust.

Este documento nao autoriza logica de negocio, integracao Polymarket, envio de ordens,
credenciais, WebSocket real, heartbeat definitivo ou LIVE_TRADING.

## Toolchain Validado
- `cargo 1.95.0`
- `rustc 1.95.0`
- `rustfmt 1.9.0-stable`
- `clippy 0.1.95`

## Comandos Obrigatorios

### Formatacao
```powershell
cargo fmt --all -- --check
```

### Build Basico
```powershell
cargo check --workspace
```

### Lint
```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

## Politica
- `cargo fmt --all -- --check` deve passar antes de qualquer etapa nova.
- `cargo check --workspace` deve passar antes de qualquer etapa nova.
- `cargo clippy --workspace --all-targets -- -D warnings` deve passar antes de qualquer etapa nova.
- Warning de Clippy e tratado como bloqueio.
- Falha de build, formatacao ou lint bloqueia avanco do checklist.
- Nenhum comando desta fase deve exigir credenciais, rede, conta real ou acesso a Polymarket.

## Tratamento de Falha
- Falha de formatacao: executar `cargo fmt --all`, revisar diff e repetir `cargo fmt --all -- --check`.
- Falha de build: registrar erro, corrigir causa minima e repetir `cargo check --workspace`.
- Falha de lint: corrigir o warning sem silenciar regra critica e repetir Clippy.
- Falha por ferramenta ausente: bloquear etapa e solicitar acao humana para instalar ou ajustar PATH.
