# 📘 POLYMARKET — GUIA DE INTEGRAÇÃO (PADRÃO AKSURIM)

## 1. PRINCÍPIO FUNDAMENTAL

A Polymarket opera como um sistema de mercado baseado em:

- Ordens (order book)
- Execução via relayer
- Liquidez fragmentada
- Dependência de latência

O sistema NÃO garante execução imediata.

---

## 2. MODELO DE EXECUÇÃO

### Tipos de ordem
- Maker (Post-Only)
- Taker (imediato, mas com risco de slippage)

### Regra crítica
Ordens podem:
- Não executar
- Executar parcialmente
- Ficar penduradas

👉 Nunca assumir sucesso

---

## 3. LATÊNCIA (PONTO CRÍTICO)

A execução envolve:

Bot → Relay → Matching Engine → Blockchain

Problemas:
- atraso de execução
- inconsistência de estado
- delay entre envio e confirmação

### Regra Aksurim
- Toda ordem deve ter timeout
- Toda ordem deve ser validada após envio
- Abort se latência exceder limite

---

## 4. WEBSOCKET (DADOS EM TEMPO REAL)

Canais relevantes:
- Market channel
- Order updates

### Observações:
- Pode haver delay
- Pode haver perda de pacote
- Não confiar cegamente

### Regra Aksurim:
- Sempre validar com estado interno
- Nunca basear decisão apenas no WS

---

## 5. AUTENTICAÇÃO

Baseada em:
- API Key
- Assinatura criptográfica

### Risco:
- Erro de assinatura invalida ordens
- Chave mal gerenciada compromete tudo

### Regra:
- Nunca logar chaves
- Isolar por bot
- Validar assinatura antes de uso

---

## 6. FEES E TICK SIZE

- Taxa baseada em bps (basis points)
- Tick size define precisão mínima de preço

### Regra crítica:
- Ordem fora do tick → rejeitada
- Fee impacta diretamente lucro

---

## 7. RATE LIMIT

Limites por:
- endpoint
- websocket

### Consequência:
- bloqueio temporário
- perda de execução

### Regra:
- Implementar retry com limite
- Backoff exponencial
- Monitorar erro 429

---

## 8. ERROS E FALHAS

Erros comuns:
- ordem rejeitada
- assinatura inválida
- mercado fechado
- rate limit

### Regra:
- Nunca ignorar erro
- Sempre logar
- Sempre tratar

---

## 9. MATCHING ENGINE

Características:
- Pode reiniciar
- Pode perder estado temporário
- Pode gerar inconsistência momentânea

### Regra:
- Revalidar estado após eventos críticos
- Nunca assumir continuidade perfeita

---

## 10. ESTADO DO SISTEMA

Nunca confiar apenas em:

- resposta da API
- estado local
- websocket

### Regra Aksurim:
Sempre validar:
- posição real
- saldo real
- ordens abertas

---

## 11. RISCO REAL DO AMBIENTE

A Polymarket não é um ambiente determinístico.

Problemas reais:
- latência variável
- execução incerta
- liquidez irregular

---

## 12. PRINCÍPIO FINAL AKSURIM

O sistema deve assumir que:

- ordens falham
- execuções atrasam
- dados podem estar inconsistentes

E ainda assim operar com controle.
