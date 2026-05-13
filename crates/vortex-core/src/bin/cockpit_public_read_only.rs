use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};
use vortex_core::cockpit_public_read_only::{
    build_post_beat_sample, render_cockpit_snapshot, render_post_beat_series_summary,
    render_visual_dashboard, render_watch_beat_status, render_web_snapshot_json, run_cockpit_once,
    BeatStatus, PostBeatSample, PostBeatSampleStatus, PostBeatSeriesStatus,
    BEAT_CAPTURE_TOLERANCE_MS, BEAT_TARGET_REMAINING_MS,
};

const WATCH_BEAT_TIMEOUT_SECONDS: u64 = 420;
const POLL_FAR_MS: u64 = 2_000;
const POLL_APPROACHING_MS: u64 = 1_000;
const POLL_NEAR_BEAT_MS: u64 = 250;
const POLL_ROLLOVER_MS: u64 = 500;
const POST_BEAT_OBSERVATION_SECONDS: u64 = 60;
const POST_BEAT_POLL_MS: u64 = 1_000;
const VISUAL_TIMEOUT_SECONDS: u64 = 90;
const WEB_TIMEOUT_SECONDS: u64 = 90;
const WEB_BIND_ADDR: &str = "127.0.0.1:8787";

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|arg| arg == "--watch-beat") {
        run_watch_beat();
        return;
    }
    if args.iter().any(|arg| arg == "--visual") {
        run_visual_dashboard(visual_timeout_seconds(&args));
        return;
    }
    if args.iter().any(|arg| arg == "--web") {
        run_web_dashboard(web_timeout_seconds(&args));
        return;
    }

    match run_cockpit_once() {
        Ok(snapshot) => {
            println!("{}", render_cockpit_snapshot(&snapshot));
        }
        Err(error) => {
            eprintln!("ERRO: cockpit PUBLIC_READ_ONLY falhou: {error}");
            std::process::exit(1);
        }
    }
}

fn run_web_dashboard(timeout_seconds: Option<u64>) {
    let listener = TcpListener::bind(WEB_BIND_ADDR).unwrap_or_else(|error| {
        eprintln!(
            "ERRO: nao foi possivel iniciar web local PUBLIC_READ_ONLY em {WEB_BIND_ADDR}: {error}"
        );
        std::process::exit(1);
    });
    listener.set_nonblocking(true).unwrap_or_else(|error| {
        eprintln!("ERRO: nao foi possivel configurar web local nao bloqueante: {error}");
        std::process::exit(1);
    });

    let started = Instant::now();
    let timeout = timeout_seconds.map(Duration::from_secs);
    let mut state = VisualLoopState::default();

    println!("POLY-VORTEX | FASE 30.2 | WEB LOCAL PUBLIC_READ_ONLY");
    println!("URL local: http://{WEB_BIND_ADDR}");
    println!("Abra no navegador para comparar com Polymarket e Binance oficiais.");
    println!("PUBLIC_READ_ONLY=true | signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY | ordem_real=false | cancelamento_real=false");
    if let Some(seconds) = timeout_seconds {
        println!("WEB_TIMEOUT={seconds}s; use --web-timeout-seconds=0 para manter continuo.");
    } else {
        println!("WEB_TIMEOUT=0; servidor continuo ate Ctrl+C.");
    }

    loop {
        if timeout.is_some_and(|limit| started.elapsed() >= limit) {
            println!(
                "WEB_TIMEOUT: timeout atingido; servidor local encerrado sem liberar acao real"
            );
            return;
        }

        match listener.accept() {
            Ok((stream, _)) => handle_web_connection(stream, started, &mut state),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(error) => {
                eprintln!("ERRO: falha no servidor web local PUBLIC_READ_ONLY: {error}");
                thread::sleep(Duration::from_millis(250));
            }
        }
    }
}

fn handle_web_connection(mut stream: TcpStream, started: Instant, state: &mut VisualLoopState) {
    if let Err(error) = stream.set_nonblocking(false) {
        eprintln!("ERRO: falha ao configurar conexao web local bloqueante: {error}");
        return;
    }

    let mut buffer = [0u8; 2048];
    let bytes_read = match stream.read(&mut buffer) {
        Ok(bytes_read) => bytes_read,
        Err(error) => {
            eprintln!("ERRO: falha ao ler request web local: {error}");
            return;
        }
    };

    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
    let Some(request_line) = request.lines().next() else {
        write_http_response(
            &mut stream,
            "400 Bad Request",
            "text/plain; charset=utf-8",
            "BAD_REQUEST",
        );
        return;
    };

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();

    if method != "GET" {
        write_http_response(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            "METHOD_BLOCKED_PUBLIC_READ_ONLY",
        );
        return;
    }

    match path {
        "/" | "/index.html" => {
            write_http_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                WEB_DASHBOARD_HTML,
            );
        }
        "/api/snapshot" => match build_web_snapshot(started, state) {
            Ok(body) => write_http_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                &body,
            ),
            Err(error) => {
                let body = format!(
                    "{{\"status\":\"ERROR\",\"message\":\"cockpit PUBLIC_READ_ONLY falhou: {}\",\"signal_operacional\":\"NAO_GERADO_PUBLIC_READ_ONLY\"}}",
                    json_escape(&error)
                );
                write_http_response(
                    &mut stream,
                    "503 Service Unavailable",
                    "application/json; charset=utf-8",
                    &body,
                );
            }
        },
        _ => write_http_response(
            &mut stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            "NOT_FOUND",
        ),
    }
}

fn build_web_snapshot(started: Instant, state: &mut VisualLoopState) -> Result<String, String> {
    state.cycle = state.cycle.saturating_add(1);
    let snapshot = run_cockpit_once().map_err(|error| error.to_string())?;
    let next_poll_ms = next_poll_interval_ms(&snapshot);
    update_visual_series_state(
        &snapshot,
        &mut state.captured_slug,
        &mut state.captured_condition_id,
        &mut state.captured_token_ids,
        &mut state.series_status,
        &mut state.post_beat_samples,
    );

    Ok(render_web_snapshot_json(
        &snapshot,
        state.cycle,
        started.elapsed().as_millis(),
        next_poll_ms,
        state.series_status,
        &state.post_beat_samples,
    ))
}

fn write_http_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

fn json_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

#[derive(Debug)]
struct VisualLoopState {
    cycle: u64,
    captured_slug: Option<String>,
    captured_condition_id: Option<String>,
    captured_token_ids: Vec<String>,
    series_status: PostBeatSeriesStatus,
    post_beat_samples: Vec<PostBeatSample>,
}

impl Default for VisualLoopState {
    fn default() -> Self {
        Self {
            cycle: 0,
            captured_slug: None,
            captured_condition_id: None,
            captured_token_ids: Vec::new(),
            series_status: PostBeatSeriesStatus::SeriesWaitingBeat,
            post_beat_samples: Vec::new(),
        }
    }
}

fn web_timeout_seconds(args: &[String]) -> Option<u64> {
    args.iter()
        .find_map(|arg| arg.strip_prefix("--web-timeout-seconds="))
        .and_then(|value| value.parse::<u64>().ok())
        .map(|seconds| if seconds == 0 { None } else { Some(seconds) })
        .unwrap_or(Some(WEB_TIMEOUT_SECONDS))
}

const WEB_DASHBOARD_HTML: &str = r#"<!doctype html>
<html lang="pt-BR">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Poly-Vortex Fase 30.2</title>
  <style>
    :root { color-scheme: dark; font-family: Inter, Segoe UI, Arial, sans-serif; background: #101214; color: #e8edf2; }
    body { margin: 0; background: #101214; }
    header { position: sticky; top: 0; z-index: 2; background: #171b20; border-bottom: 1px solid #2c333b; padding: 14px 18px; }
    h1 { margin: 0 0 8px; font-size: 20px; letter-spacing: 0; }
    main { padding: 16px; display: grid; grid-template-columns: repeat(auto-fit, minmax(340px, 1fr)); gap: 12px; }
    section { background: #181d23; border: 1px solid #2e3741; border-radius: 8px; padding: 12px; }
    h2 { margin: 0 0 10px; font-size: 15px; color: #f1f5f9; letter-spacing: 0; }
    .bar { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
    .pill { padding: 4px 8px; border-radius: 999px; background: #26313b; color: #dce7f3; font-size: 12px; }
    .ok { color: #8ee6a8; }
    .warn { color: #ffd166; }
    .bad { color: #ff8a8a; }
    .muted { color: #9aa7b4; }
    .grid { display: grid; grid-template-columns: 150px minmax(0, 1fr); gap: 6px 10px; font-size: 13px; }
    .label { color: #9aa7b4; }
    .value { overflow-wrap: anywhere; }
    .full { grid-column: 1 / -1; }
    a { color: #87cefa; text-decoration: none; }
    a:hover { text-decoration: underline; }
    table { width: 100%; border-collapse: collapse; font-size: 13px; }
    th, td { border-bottom: 1px solid #2e3741; padding: 6px 4px; text-align: left; }
    th { color: #9aa7b4; font-weight: 600; }
    .notice { background: #242a31; border-left: 3px solid #ffd166; padding: 8px; font-size: 13px; color: #f5d68b; }
  </style>
</head>
<body>
  <header>
    <h1>Poly-Vortex | Fase 30.2 | PUBLIC_READ_ONLY</h1>
    <div class="bar" id="header-pills"></div>
  </header>
  <main>
    <section>
      <h2>Binance BTCUSDT</h2>
      <div class="grid" id="binance"></div>
    </section>
    <section>
      <h2>Polymarket BTC Up/Down 5m</h2>
      <div class="grid" id="polymarket"></div>
    </section>
    <section class="full">
      <h2>Orderbook Público Polymarket</h2>
      <div id="orderbooks"></div>
    </section>
    <section>
      <h2>Beat 4:58</h2>
      <div class="grid" id="beat"></div>
    </section>
    <section>
      <h2>Movimento e Reação</h2>
      <div class="notice">Divergência observacional não é sinal de entrada.</div>
      <div class="grid" id="movement" style="margin-top:10px"></div>
    </section>
    <section>
      <h2>Série e Métricas Públicas</h2>
      <div class="grid" id="series"></div>
    </section>
    <section>
      <h2>Segurança</h2>
      <div class="grid" id="security"></div>
    </section>
    <section>
      <h2>Links Oficiais</h2>
      <div class="grid" id="links"></div>
    </section>
  </main>
  <script>
    const text = (value) => value === null || value === undefined || value === '' ? 'INSUFFICIENT_DATA' : String(value);
    const cls = (value) => {
      const v = text(value);
      if (v.includes('OK') || v.includes('ALIGNED') || v === 'true') return 'ok';
      if (v.includes('BLOCK') || v.includes('ATIVO') || v.includes('BLOQUE') || v.includes('ERROR')) return 'bad';
      if (v.includes('INSUFFICIENT') || v.includes('PARTIAL') || v.includes('OBSERVATIONAL')) return 'warn';
      return '';
    };
    const rows = (id, pairs) => {
      document.getElementById(id).innerHTML = pairs.map(([k, v]) =>
        `<div class="label">${k}</div><div class="value ${cls(v)}">${text(v)}</div>`
      ).join('');
    };
    const link = (href, label) => href ? `<a href="${href}" target="_blank" rel="noreferrer">${label}</a>` : 'INSUFFICIENT_DATA';
    async function refresh() {
      try {
        const response = await fetch('/api/snapshot', { cache: 'no-store' });
        const data = await response.json();
        document.getElementById('header-pills').innerHTML = [
          ['visual_state', data.visual_state],
          ['cycle', data.cycle],
          ['signal_operacional', data.signal_operacional],
          ['is_tradable', data.security?.is_tradable],
          ['can_send_orders', data.security?.can_send_orders],
          ['can_cancel_orders', data.security?.can_cancel_orders]
        ].map(([k, v]) => `<span class="pill ${cls(v)}">${k}=${text(v)}</span>`).join('');
        rows('binance', [
          ['price', data.binance?.price], ['bid', data.binance?.bid], ['ask', data.binance?.ask],
          ['spread', data.binance?.spread], ['delta desde beat', data.binance?.delta_from_beat],
          ['direção pós-beat', data.binance?.direction_from_beat],
          ['latência ticker/book', `${text(data.binance?.ticker_latency_ms)}ms / ${text(data.binance?.book_latency_ms)}ms`]
        ]);
        rows('polymarket', [
          ['result', data.polymarket?.result], ['confidence', data.polymarket?.confidence_score],
          ['remaining_ms', data.polymarket?.remaining_ms], ['slug atual', data.polymarket?.current_slug],
          ['próximo slug', data.polymarket?.next_slug], ['condition_id', data.polymarket?.condition_id],
          ['outcomes', (data.polymarket?.outcomes || []).join(', ')],
          ['token_ids', (data.polymarket?.token_ids_short || []).join(', ')],
          ['title', data.polymarket?.title]
        ]);
        const books = data.orderbooks || [];
        document.getElementById('orderbooks').innerHTML = books.length ? `<table><thead><tr><th>Outcome</th><th>Token</th><th>Bid</th><th>Ask</th><th>Mid</th><th>Spread</th><th>Depth</th><th>Status</th><th>Latência</th></tr></thead><tbody>${books.map(b => `<tr><td>${text(b.outcome)}</td><td>${text(b.token_id_short)}</td><td>${text(b.bid)}</td><td>${text(b.ask)}</td><td>${text(b.mid)}</td><td>${text(b.spread)}</td><td>${text(b.depth_bids)}/${text(b.depth_asks)}</td><td class="${cls(b.status)}">${text(b.status)}</td><td>${text(b.latency_ms)}ms</td></tr>`).join('')}</tbody></table>` : '<span class="warn">BLOCKED_BY_POLICY_OR_INSUFFICIENT_DATA</span>';
        rows('beat', [
          ['status', data.beat?.status], ['beat_remaining_ms', data.beat?.beat_remaining_ms],
          ['beat Binance', data.beat?.binance_price], ['beat Up mid', data.beat?.up_mid],
          ['beat Down mid', data.beat?.down_mid], ['slug', data.beat?.slug],
          ['condition_id', data.beat?.condition_id], ['motivo', data.beat?.reason]
        ]);
        rows('movement', [
          ['beat Binance', data.movement?.beat_binance_price], ['Binance atual', data.movement?.current_binance_price],
          ['delta Binance', data.movement?.binance_delta_from_beat], ['direção Binance', data.movement?.binance_direction_from_beat],
          ['beat Up/current Up', `${text(data.polymarket_reaction?.beat_up_mid)} / ${text(data.polymarket_reaction?.current_up_mid)}`],
          ['delta Up', data.polymarket_reaction?.up_delta_from_beat],
          ['beat Down/current Down', `${text(data.polymarket_reaction?.beat_down_mid)} / ${text(data.polymarket_reaction?.current_down_mid)}`],
          ['delta Down', data.polymarket_reaction?.down_delta_from_beat],
          ['reação', data.polymarket_reaction?.reaction], ['divergência', data.divergence?.status],
          ['motivo', data.divergence?.reason]
        ]);
        rows('series', [
          ['series_status', data.series?.status], ['sample_count', data.series?.sample_count],
          ['metrics_status', data.series?.metrics_status], ['volatility/stddev', data.series?.binance_volatility_stddev],
          ['direction_bias', data.series?.binance_direction_bias], ['OFI status', data.series?.ofi_status],
          ['OFI value', data.series?.ofi_value], ['CVD status', data.series?.cvd_status],
          ['CVD value', data.series?.cvd_value]
        ]);
        rows('security', [
          ['env_lido', data.security?.env_lido], ['credenciais_usadas', data.security?.credenciais_usadas],
          ['private_key_usada', data.security?.private_key_usada], ['headers_auth', data.security?.headers_auth],
          ['chamada_privada', data.security?.chamada_privada], ['chamada_mutavel', data.security?.chamada_mutavel],
          ['AUTH-BLOCKER-001', data.security?.auth_blocker_001], ['BLOCKER-001', data.security?.blocker_001],
          ['CLOB_PRIVADO', data.security?.clob_privado], ['ORDEM_REAL', data.security?.ordem_real],
          ['CANCELAMENTO_REAL', data.security?.cancelamento_real], ['LIVE_TRADING', data.security?.live_trading]
        ]);
        rows('links', [
          ['Polymarket atual', link(data.links?.polymarket_current, text(data.polymarket?.current_slug))],
          ['Binance BTCUSDT', link(data.links?.binance_btcusdt, 'BTC_USDT')]
        ]);
      } catch (error) {
        document.getElementById('header-pills').innerHTML = `<span class="pill bad">SOURCE_UNAVAILABLE=${error}</span>`;
      }
    }
    refresh();
    setInterval(refresh, 1000);
  </script>
</body>
</html>"#;

fn run_visual_dashboard(timeout_seconds: Option<u64>) {
    let started = Instant::now();
    let timeout = timeout_seconds.map(Duration::from_secs);
    let mut cycle = 0u64;
    let mut captured_slug: Option<String> = None;
    let mut captured_condition_id: Option<String> = None;
    let mut captured_token_ids: Vec<String> = Vec::new();
    let mut series_status = PostBeatSeriesStatus::SeriesWaitingBeat;
    let mut post_beat_samples: Vec<PostBeatSample> = Vec::new();

    loop {
        if timeout.is_some_and(|limit| started.elapsed() >= limit) {
            println!(
                "VISUAL_TIMEOUT: timeout={}s atingido; painel encerrado sem liberar acao real",
                timeout_seconds.unwrap_or_default()
            );
            return;
        }

        cycle = cycle.saturating_add(1);
        let snapshot = match run_cockpit_once() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                eprintln!("ERRO: ciclo visual PUBLIC_READ_ONLY falhou: {error}");
                thread::sleep(Duration::from_millis(POLL_FAR_MS));
                continue;
            }
        };

        let next_poll_ms = next_poll_interval_ms(&snapshot);
        update_visual_series_state(
            &snapshot,
            &mut captured_slug,
            &mut captured_condition_id,
            &mut captured_token_ids,
            &mut series_status,
            &mut post_beat_samples,
        );

        print!("\x1B[2J\x1B[H");
        println!(
            "{}",
            render_visual_dashboard(
                &snapshot,
                cycle,
                started.elapsed().as_millis(),
                next_poll_ms,
                series_status,
                &post_beat_samples
            )
        );

        thread::sleep(Duration::from_millis(next_poll_ms));
    }
}

fn visual_timeout_seconds(args: &[String]) -> Option<u64> {
    args.iter()
        .find_map(|arg| arg.strip_prefix("--visual-timeout-seconds="))
        .and_then(|value| value.parse::<u64>().ok())
        .map(|seconds| if seconds == 0 { None } else { Some(seconds) })
        .unwrap_or(Some(VISUAL_TIMEOUT_SECONDS))
}

fn run_watch_beat() {
    let started = Instant::now();
    let timeout = Duration::from_secs(WATCH_BEAT_TIMEOUT_SECONDS);
    let mut cycle = 0u64;
    let mut post_beat_started: Option<Instant> = None;
    let mut captured_slug: Option<String> = None;
    let mut captured_condition_id: Option<String> = None;
    let mut captured_token_ids: Vec<String> = Vec::new();
    let mut series_status = PostBeatSeriesStatus::SeriesWaitingBeat;
    let mut post_beat_samples: Vec<PostBeatSample> = Vec::new();

    println!(
        "POLY-VORTEX | FASE 29 | WATCH BEAT PUBLIC_READ_ONLY iniciado | timeout={}s | janela={}..={}ms | post_beat_observation={}s | series=in_memory_public_only | metrics=public_observational_only",
        WATCH_BEAT_TIMEOUT_SECONDS,
        BEAT_TARGET_REMAINING_MS - BEAT_CAPTURE_TOLERANCE_MS,
        BEAT_TARGET_REMAINING_MS + BEAT_CAPTURE_TOLERANCE_MS,
        POST_BEAT_OBSERVATION_SECONDS
    );

    loop {
        if started.elapsed() >= timeout {
            eprintln!(
                "WATCH_BEAT_TIMEOUT: timeout atingido sem BEAT_CAPTURED; nenhuma acao real foi liberada"
            );
            std::process::exit(2);
        }

        cycle = cycle.saturating_add(1);
        let snapshot = match run_cockpit_once() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                eprintln!("ERRO: ciclo watch PUBLIC_READ_ONLY falhou: {error}");
                thread::sleep(Duration::from_millis(POLL_FAR_MS));
                continue;
            }
        };

        let next_poll_ms = next_poll_interval_ms(&snapshot);
        println!(
            "{}",
            render_watch_beat_status(
                &snapshot,
                cycle,
                started.elapsed().as_millis(),
                next_poll_ms
            )
        );

        if snapshot.beat.status == BeatStatus::BeatCaptured {
            if post_beat_started.is_none() {
                post_beat_started = Some(Instant::now());
                captured_slug = snapshot.beat.beat_slug.clone();
                captured_condition_id = snapshot.beat.beat_condition_id.clone();
                captured_token_ids = snapshot.beat.beat_token_ids.clone();
                series_status = PostBeatSeriesStatus::SeriesCollecting;
                println!("WATCH_BEAT_RESULT=BEAT_CAPTURED");
            }

            if !same_market_as_captured(
                &snapshot,
                captured_slug.as_deref(),
                captured_condition_id.as_deref(),
                &captured_token_ids,
            ) {
                series_status = PostBeatSeriesStatus::SeriesExpiredByRollover;
                println!("WATCH_BEAT_RESULT=POST_BEAT_ROLLOVER_DETECTED; delta anterior expirado");
                println!(
                    "{}",
                    render_post_beat_series_summary(series_status, &post_beat_samples)
                );
                println!("{}", render_cockpit_snapshot(&snapshot));
                return;
            }

            let sample_index = post_beat_samples.len().saturating_add(1) as u64;
            let sample = build_post_beat_sample(sample_index, &snapshot);
            match sample.sample_status {
                PostBeatSampleStatus::SampleSourceUnavailable => {
                    series_status = PostBeatSeriesStatus::SeriesSourceUnavailable;
                }
                PostBeatSampleStatus::SamplePartialData => {
                    if series_status != PostBeatSeriesStatus::SeriesSourceUnavailable {
                        series_status = PostBeatSeriesStatus::SeriesPartialData;
                    }
                }
                PostBeatSampleStatus::SampleOk => {
                    if series_status != PostBeatSeriesStatus::SeriesSourceUnavailable
                        && series_status != PostBeatSeriesStatus::SeriesPartialData
                    {
                        series_status = PostBeatSeriesStatus::SeriesCollecting;
                    }
                }
                PostBeatSampleStatus::SampleBlockedByPolicy => {
                    series_status = PostBeatSeriesStatus::SeriesBlockedByPolicy;
                }
            }
            post_beat_samples.push(sample);
            println!(
                "{}",
                render_post_beat_series_summary(series_status, &post_beat_samples)
            );

            let observed_for = post_beat_started
                .map(|instant| instant.elapsed())
                .unwrap_or_default();
            if observed_for >= Duration::from_secs(POST_BEAT_OBSERVATION_SECONDS) {
                series_status = PostBeatSeriesStatus::SeriesCompleted;
                println!(
                    "WATCH_BEAT_RESULT=POST_BEAT_OBSERVED_{}S",
                    POST_BEAT_OBSERVATION_SECONDS
                );
                println!(
                    "{}",
                    render_post_beat_series_summary(series_status, &post_beat_samples)
                );
                println!("{}", render_cockpit_snapshot(&snapshot));
                return;
            }
        } else if post_beat_started.is_some() {
            series_status = PostBeatSeriesStatus::SeriesExpiredByRollover;
            println!(
                "WATCH_BEAT_RESULT=POST_BEAT_STOPPED_STATUS_CHANGED; status_atual={}",
                snapshot.beat.status
            );
            println!(
                "{}",
                render_post_beat_series_summary(series_status, &post_beat_samples)
            );
            println!("{}", render_cockpit_snapshot(&snapshot));
            return;
        }

        thread::sleep(Duration::from_millis(next_poll_ms));
    }
}

fn update_visual_series_state(
    snapshot: &vortex_core::cockpit_public_read_only::CockpitVisualSnapshot,
    captured_slug: &mut Option<String>,
    captured_condition_id: &mut Option<String>,
    captured_token_ids: &mut Vec<String>,
    series_status: &mut PostBeatSeriesStatus,
    post_beat_samples: &mut Vec<PostBeatSample>,
) {
    if snapshot.beat.status != BeatStatus::BeatCaptured {
        if !post_beat_samples.is_empty() {
            *series_status = PostBeatSeriesStatus::SeriesExpiredByRollover;
        } else if snapshot.beat.status == BeatStatus::BeatMissed {
            *series_status = PostBeatSeriesStatus::SeriesWaitingBeat;
        }
        return;
    }

    if captured_slug.is_none() {
        *captured_slug = snapshot.beat.beat_slug.clone();
        *captured_condition_id = snapshot.beat.beat_condition_id.clone();
        *captured_token_ids = snapshot.beat.beat_token_ids.clone();
        *series_status = PostBeatSeriesStatus::SeriesCollecting;
    }

    if !same_market_as_captured(
        snapshot,
        captured_slug.as_deref(),
        captured_condition_id.as_deref(),
        captured_token_ids,
    ) {
        *series_status = PostBeatSeriesStatus::SeriesExpiredByRollover;
        *captured_slug = snapshot.beat.beat_slug.clone();
        *captured_condition_id = snapshot.beat.beat_condition_id.clone();
        *captured_token_ids = snapshot.beat.beat_token_ids.clone();
        post_beat_samples.clear();
        return;
    }

    let sample_index = post_beat_samples.len().saturating_add(1) as u64;
    let sample = build_post_beat_sample(sample_index, snapshot);
    match sample.sample_status {
        PostBeatSampleStatus::SampleSourceUnavailable => {
            *series_status = PostBeatSeriesStatus::SeriesSourceUnavailable;
        }
        PostBeatSampleStatus::SamplePartialData => {
            if *series_status != PostBeatSeriesStatus::SeriesSourceUnavailable {
                *series_status = PostBeatSeriesStatus::SeriesPartialData;
            }
        }
        PostBeatSampleStatus::SampleOk => {
            if *series_status != PostBeatSeriesStatus::SeriesSourceUnavailable
                && *series_status != PostBeatSeriesStatus::SeriesPartialData
            {
                *series_status = PostBeatSeriesStatus::SeriesCollecting;
            }
        }
        PostBeatSampleStatus::SampleBlockedByPolicy => {
            *series_status = PostBeatSeriesStatus::SeriesBlockedByPolicy;
        }
    }
    post_beat_samples.push(sample);
}

fn next_poll_interval_ms(
    snapshot: &vortex_core::cockpit_public_read_only::CockpitVisualSnapshot,
) -> u64 {
    if snapshot.beat.status == BeatStatus::BeatCaptured {
        return POST_BEAT_POLL_MS;
    }

    let Some(remaining_ms) = snapshot.market_discovery.current_time_remaining_ms else {
        return POLL_FAR_MS;
    };

    let window_min = BEAT_TARGET_REMAINING_MS - BEAT_CAPTURE_TOLERANCE_MS;
    let window_max = BEAT_TARGET_REMAINING_MS + BEAT_CAPTURE_TOLERANCE_MS;

    if remaining_ms > window_max + 30_000 {
        POLL_FAR_MS
    } else if remaining_ms > window_max + 5_000 {
        POLL_APPROACHING_MS
    } else if remaining_ms >= window_min - 5_000 {
        POLL_NEAR_BEAT_MS
    } else if remaining_ms <= 60_000 {
        POLL_ROLLOVER_MS
    } else {
        POLL_FAR_MS
    }
}

fn same_market_as_captured(
    snapshot: &vortex_core::cockpit_public_read_only::CockpitVisualSnapshot,
    captured_slug: Option<&str>,
    captured_condition_id: Option<&str>,
    captured_token_ids: &[String],
) -> bool {
    snapshot.market_discovery.current_slug.as_deref() == captured_slug
        && snapshot.market_discovery.current_condition_id.as_deref() == captured_condition_id
        && snapshot.market_discovery.current_token_ids == captured_token_ids
        && snapshot.beat.beat_slug.as_deref() == captured_slug
        && snapshot.beat.beat_condition_id.as_deref() == captured_condition_id
        && snapshot.beat.beat_token_ids == captured_token_ids
}
