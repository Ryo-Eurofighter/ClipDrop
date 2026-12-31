use crate::autostart::set_autostart;
use crate::config::AppConfig;
use crate::discovery::discover_devices;
use crate::sender::ping_device;
use crate::state::SharedState;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tiny_http::{Header, Method, Response, Server, StatusCode};

pub fn start_ui_server(state: Arc<SharedState>) {
    let preferred = state.ui_port.load(Ordering::Relaxed) as u16;
    let server = Server::http(format!("127.0.0.1:{preferred}"))
        .or_else(|_| Server::http("127.0.0.1:0"))
        .expect("Failed to bind local ClipDrop UI server");

    if let Some(addr) = server.server_addr().to_ip() {
        state.ui_port.store(addr.port() as u64, Ordering::Relaxed);
    }

    for mut req in server.incoming_requests() {
        if state.should_quit.load(Ordering::Relaxed) {
            break;
        }

        let url = req.url().to_string();
        let path = url.split('?').next().unwrap_or("/");

        match (req.method(), path) {
            (&Method::Get, "/") => {
                let resp = Response::from_string(DASHBOARD_HTML)
                    .with_header(header("Content-Type", "text/html; charset=utf-8"));
                let _ = req.respond(resp);
            }
            (&Method::Get, "/api/status") => {
                let snap = state.snapshot();
                let body = serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string());
                let resp = Response::from_string(body)
                    .with_header(header("Content-Type", "application/json"));
                let _ = req.respond(resp);
            }
            (&Method::Post, "/api/config") => {
                let mut body = String::new();
                let _ = req.as_reader().read_to_string(&mut body);
                match serde_json::from_str::<AppConfig>(&body) {
                    Ok(mut incoming) => {
                        let autostart_err = set_autostart(incoming.autostart).err();
                        incoming.watch_folders = incoming
                            .watch_folders
                            .into_iter()
                            .map(|f| f.trim().to_string())
                            .filter(|f| !f.is_empty())
                            .collect();
                        incoming.device_host = incoming.device_host.trim().to_string();
                        incoming.device_pin = incoming.device_pin.trim().to_string();
                        incoming.device_name = incoming.device_name.trim().to_string();

                        if let Err(e) = incoming.save() {
                            respond_json(req, 500, &format!(r#"{{"ok":false,"error":{:?}}}"#, e));
                            continue;
                        }
                        if let Ok(mut cfg) = state.config.lock() {
                            *cfg = incoming;
                        }
                        state.bump_watcher();

                        let payload = serde_json::json!({
                            "ok": true,
                            "warning": autostart_err
                        });
                        respond_json(req, 200, &payload.to_string());
                    }
                    Err(e) => {
                        let payload = serde_json::json!({ "ok": false, "error": e.to_string() });
                        respond_json(req, 400, &payload.to_string());
                    }
                }
            }
            (&Method::Post, "/api/discover") => {
                let devices = discover_devices(Duration::from_millis(1600));
                let payload = serde_json::json!({ "ok": true, "devices": devices });
                respond_json(req, 200, &payload.to_string());
            }
            (&Method::Post, "/api/ping") => {
                let mut body = String::new();
                let _ = req.as_reader().read_to_string(&mut body);
                #[derive(serde::Deserialize)]
                struct PingReq {
                    host: String,
                    port: u16,
                }
                let target = serde_json::from_str::<PingReq>(&body).ok().or_else(|| {
                    state.config.lock().ok().map(|c| PingReq {
                        host: c.device_host.clone(),
                        port: c.device_port,
                    })
                });
                match target {
                    Some(t) => match ping_device(&t.host, t.port) {
                        Ok(info) => {
                            let payload = serde_json::json!({ "ok": true, "device": info });
                            respond_json(req, 200, &payload.to_string());
                        }
                        Err(e) => {
                            let payload = serde_json::json!({ "ok": false, "error": e });
                            respond_json(req, 200, &payload.to_string());
                        }
                    },
                    None => respond_json(req, 400, r#"{"ok":false,"error":"Invalid request"}"#),
                }
            }
            (&Method::Post, "/api/pause") => {
                if let Ok(mut cfg) = state.config.lock() {
                    cfg.paused = !cfg.paused;
                    let _ = cfg.save();
                    let payload = serde_json::json!({ "ok": true, "paused": cfg.paused });
                    respond_json(req, 200, &payload.to_string());
                } else {
                    respond_json(req, 500, r#"{"ok":false}"#);
                }
            }
            _ => {
                let resp = Response::from_string("Not Found").with_status_code(StatusCode(404));
                let _ = req.respond(resp);
            }
        }
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).unwrap()
}

fn respond_json(req: tiny_http::Request, status: u16, body: &str) {
    let resp = Response::from_string(body)
        .with_status_code(StatusCode(status))
        .with_header(header("Content-Type", "application/json"));
    let _ = req.respond(resp);
}

const DASHBOARD_HTML: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>ClipDrop — Desktop Agent</title>
<style>
  :root {
    --bg: #0a0a0c;
    --surface: #121216;
    --surface-2: #19191f;
    --border: #262630;
    --text: #f3f3f7;
    --muted: #8b8b99;
    --accent: #ef4444;
    --accent-soft: rgba(239,68,68,0.14);
    --ok: #22c55e;
    --warn: #f59e0b;
    --radius: 14px;
  }
  * { box-sizing: border-box; }
  body {
    margin: 0;
    background: var(--bg);
    color: var(--text);
    font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    line-height: 1.45;
  }
  .wrap { max-width: 920px; margin: 0 auto; padding: 28px 20px 60px; }
  header {
    display: flex; align-items: center; justify-content: space-between;
    gap: 16px; margin-bottom: 24px; flex-wrap: wrap;
  }
  .brand { display: flex; align-items: center; gap: 12px; }
  .dot {
    width: 12px; height: 12px; border-radius: 999px;
    background: var(--accent); box-shadow: 0 0 14px var(--accent);
  }
  h1 { margin: 0; font-size: 22px; letter-spacing: -0.02em; }
  .subtitle { font-size: 13px; color: var(--muted); }
  .pill {
    display: inline-flex; align-items: center; gap: 8px;
    padding: 6px 12px; border-radius: 999px;
    background: var(--surface); border: 1px solid var(--border);
    font-size: 12px; font-weight: 600;
  }
  .pill .s { width: 8px; height: 8px; border-radius: 50%; background: var(--ok); }
  .pill.paused .s { background: var(--warn); }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  @media (max-width: 740px) { .grid { grid-template-columns: 1fr; } }
  .card {
    background: var(--surface); border: 1px solid var(--border);
    border-radius: var(--radius); padding: 18px;
  }
  .card.full { grid-column: 1 / -1; }
  .card h2 {
    margin: 0 0 14px; font-size: 13px; text-transform: uppercase;
    letter-spacing: 0.08em; color: var(--muted);
  }
  label { display: block; font-size: 12px; color: var(--muted); margin: 10px 0 5px; }
  input[type="text"], input[type="number"], input[type="password"] {
    width: 100%; background: var(--surface-2); color: var(--text);
    border: 1px solid var(--border); border-radius: 10px;
    padding: 9px 12px; font-size: 14px; outline: none;
  }
  input:focus { border-color: var(--accent); }
  .row { display: flex; gap: 10px; align-items: center; }
  .row > * { flex: 1; }
  button {
    background: var(--surface-2); color: var(--text);
    border: 1px solid var(--border); border-radius: 10px;
    padding: 9px 14px; font-size: 13px; font-weight: 600;
    cursor: pointer; transition: 0.15s;
  }
  button:hover { border-color: #3f3f4e; background: #202028; }
  button.primary {
    background: var(--accent); border-color: var(--accent); color: #fff;
  }
  button.primary:hover { filter: brightness(1.08); }
  button.ghost { padding: 6px 10px; font-size: 12px; }
  .folders { display: flex; flex-direction: column; gap: 8px; margin-bottom: 10px; }
  .folder-item {
    display: flex; align-items: center; justify-content: space-between;
    gap: 10px; background: var(--surface-2); border: 1px solid var(--border);
    padding: 8px 12px; border-radius: 10px; font-size: 13px; word-break: break-all;
  }
  .switches { display: flex; flex-direction: column; gap: 10px; margin-top: 12px; }
  .switch {
    display: flex; align-items: center; justify-content: space-between;
    font-size: 13px; gap: 12px;
  }
  .devices { display: flex; flex-direction: column; gap: 8px; margin-top: 10px; }
  .device-btn {
    text-align: left; display: flex; justify-content: space-between; align-items: center;
  }
  .stats { display: flex; gap: 12px; margin-bottom: 12px; }
  .stat {
    flex: 1; background: var(--surface-2); border: 1px solid var(--border);
    border-radius: 10px; padding: 10px 12px;
  }
  .stat .v { font-size: 20px; font-weight: 700; }
  .stat .k { font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.06em; }
  .history { display: flex; flex-direction: column; gap: 8px; max-height: 300px; overflow-y: auto; }
  .h-item {
    display: flex; justify-content: space-between; gap: 12px; align-items: center;
    padding: 9px 12px; border-radius: 10px; background: var(--surface-2);
    border: 1px solid var(--border); font-size: 13px;
  }
  .h-item.fail { border-color: rgba(239,68,68,0.45); }
  .h-meta { font-size: 11px; color: var(--muted); }
  .badge {
    font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 999px;
    background: rgba(34,197,94,0.15); color: var(--ok);
  }
  .badge.fail { background: var(--accent-soft); color: var(--accent); }
  #toast {
    position: fixed; bottom: 20px; right: 20px; background: #1e1e26;
    border: 1px solid var(--border); padding: 10px 14px; border-radius: 10px;
    font-size: 13px; opacity: 0; pointer-events: none; transition: opacity 0.2s;
  }
  #toast.show { opacity: 1; }
  .active-bar {
    display: none; margin-bottom: 16px; padding: 10px 14px;
    border-radius: 10px; background: var(--accent-soft);
    border: 1px solid rgba(239,68,68,0.35); font-size: 13px;
  }
  .active-bar.show { display: block; }
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div class="brand">
      <div class="dot"></div>
      <div>
        <h1>ClipDrop</h1>
        <div class="subtitle">Local-first clip &amp; screenshot streamer for Android</div>
      </div>
    </div>
    <div class="row" style="flex:0 0 auto;">
      <span id="statusPill" class="pill"><span class="s"></span><span id="statusText">Watching</span></span>
      <button id="pauseBtn" onclick="togglePause()">Pause</button>
      <button class="primary" onclick="saveConfig()">Save Settings</button>
    </div>
  </header>

  <div id="activeBar" class="active-bar"></div>

  <div class="grid">
    <section class="card">
      <h2>Android Device</h2>
      <div class="row">
        <div>
          <label>Device IP (LAN / VPN)</label>
          <input id="deviceHost" type="text" placeholder="192.168.1.42" />
        </div>
        <div style="max-width:110px;">
          <label>Port</label>
          <input id="devicePort" type="number" value="48765" />
        </div>
      </div>
      <label>6-Digit PIN (shown in Android app)</label>
      <input id="devicePin" type="text" placeholder="e.g. 482910" />
      <label>Device Label (optional)</label>
      <input id="deviceName" type="text" placeholder="My Phone" />
      <div class="row" style="margin-top:14px;">
        <button onclick="scanLan()">Scan LAN</button>
        <button onclick="testPing()">Test Connection</button>
      </div>
      <div id="devicesList" class="devices"></div>
    </section>

    <section class="card">
      <h2>Watch Folders</h2>
      <div id="foldersList" class="folders"></div>
      <div class="row">
        <input id="newFolder" type="text" placeholder="C:\Users\You\Videos\NVIDIA" />
        <button style="flex:0 0 auto;" onclick="addFolder()">Add</button>
      </div>
      <label>File extensions (comma-separated)</label>
      <input id="extensions" type="text" />
      <div class="switches">
        <label class="switch"><span>Include subfolders</span><input id="subfolders" type="checkbox" /></label>
        <label class="switch"><span>Start with Windows</span><input id="autostart" type="checkbox" /></label>
        <label class="switch"><span>Open dashboard on manual launch</span><input id="openOnStart" type="checkbox" /></label>
      </div>
    </section>

    <section class="card full">
      <h2>Transfer Activity</h2>
      <div class="stats">
        <div class="stat"><div class="v" id="statSent">0</div><div class="k">Delivered</div></div>
        <div class="stat"><div class="v" id="statFail">0</div><div class="k">Failed</div></div>
        <div class="stat"><div class="v" id="statFolders">0</div><div class="k">Watched Folders</div></div>
      </div>
      <div id="historyList" class="history"></div>
    </section>
  </div>
</div>
<div id="toast"></div>

<script>
let currentCfg = null;
let loaded = false;

function toast(msg) {
  const el = document.getElementById('toast');
  el.textContent = msg;
  el.classList.add('show');
  setTimeout(() => el.classList.remove('show'), 2800);
}

function fmtBytes(b) {
  if (!b) return '0 B';
  if (b < 1024) return b + ' B';
  if (b < 1048576) return (b / 1024).toFixed(1) + ' KB';
  return (b / 1048576).toFixed(2) + ' MB';
}

function renderFolders() {
  const wrap = document.getElementById('foldersList');
  wrap.innerHTML = '';
  const list = (currentCfg && currentCfg.watch_folders) || [];
  if (!list.length) {
    wrap.innerHTML = '<div class="subtitle">No folders added yet. Add your NVIDIA, OBS, or ShareX folder below.</div>';
    return;
  }
  list.forEach((f, i) => {
    const row = document.createElement('div');
    row.className = 'folder-item';
    const span = document.createElement('span');
    span.textContent = f;
    const btn = document.createElement('button');
    btn.className = 'ghost';
    btn.textContent = 'Remove';
    btn.onclick = () => { currentCfg.watch_folders.splice(i, 1); renderFolders(); };
    row.append(span, btn);
    wrap.append(row);
  });
}

function addFolder() {
  const inp = document.getElementById('newFolder');
  const val = inp.value.trim();
  if (!val) return;
  if (!currentCfg.watch_folders.includes(val)) {
    currentCfg.watch_folders.push(val);
    renderFolders();
  }
  inp.value = '';
}

function fillForm(cfg) {
  currentCfg = JSON.parse(JSON.stringify(cfg));
  document.getElementById('deviceHost').value = cfg.device_host || '';
  document.getElementById('devicePort').value = cfg.device_port || 48765;
  document.getElementById('devicePin').value = cfg.device_pin || '';
  document.getElementById('deviceName').value = cfg.device_name || '';
  document.getElementById('extensions').value = (cfg.extensions || []).join(', ');
  document.getElementById('subfolders').checked = !!cfg.include_subdirectories;
  document.getElementById('autostart').checked = !!cfg.autostart;
  document.getElementById('openOnStart').checked = !!cfg.open_dashboard_on_start;
  renderFolders();
}

async function saveConfig() {
  if (!currentCfg) return;
  currentCfg.device_host = document.getElementById('deviceHost').value.trim();
  currentCfg.device_port = parseInt(document.getElementById('devicePort').value, 10) || 48765;
  currentCfg.device_pin = document.getElementById('devicePin').value.trim();
  currentCfg.device_name = document.getElementById('deviceName').value.trim();
  currentCfg.extensions = document.getElementById('extensions').value.split(',').map(s => s.trim().replace(/^\./,'').toLowerCase()).filter(Boolean);
  currentCfg.include_subdirectories = document.getElementById('subfolders').checked;
  currentCfg.autostart = document.getElementById('autostart').checked;
  currentCfg.open_dashboard_on_start = document.getElementById('openOnStart').checked;

  const res = await fetch('/api/config', {
    method: 'POST',
    headers: {'Content-Type': 'application/json'},
    body: JSON.stringify(currentCfg)
  });
  const data = await res.json();
  if (data.ok) toast('Settings saved');
  else toast('Error: ' + (data.error || 'failed'));
  refreshStatus(false);
}

async function togglePause() {
  const res = await fetch('/api/pause', { method: 'POST' });
  const data = await res.json();
  if (currentCfg) currentCfg.paused = data.paused;
  toast(data.paused ? 'Watching paused' : 'Watching resumed');
  refreshStatus(false);
}

async function scanLan() {
  const list = document.getElementById('devicesList');
  list.innerHTML = '<div class="subtitle">Scanning local network...</div>';
  const res = await fetch('/api/discover', { method: 'POST' });
  const data = await res.json();
  list.innerHTML = '';
  if (!data.devices || !data.devices.length) {
    list.innerHTML = '<div class="subtitle">No phones found. Make sure ClipDrop Receiver is ON and on the same Wi-Fi/VPN.</div>';
    return;
  }
  data.devices.forEach(d => {
    const b = document.createElement('button');
    b.className = 'device-btn';
    b.innerHTML = `<span><strong>${d.name}</strong></span><span class="subtitle">${d.host}:${d.port}</span>`;
    b.onclick = () => {
      document.getElementById('deviceHost').value = d.host;
      document.getElementById('devicePort').value = d.port;
      document.getElementById('deviceName').value = d.name;
      toast('Selected ' + d.name + ' — enter PIN and Save');
    };
    list.append(b);
  });
}

async function testPing() {
  const host = document.getElementById('deviceHost').value.trim();
  const port = parseInt(document.getElementById('devicePort').value, 10) || 48765;
  const res = await fetch('/api/ping', {
    method: 'POST',
    headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({ host, port })
  });
  const data = await res.json();
  if (data.ok) toast('Online: ' + data.device.name);
  else toast('Offline: ' + data.error);
}

async function refreshStatus(syncForm) {
  try {
    const res = await fetch('/api/status');
    const s = await res.json();
    if (!loaded || syncForm) {
      fillForm(s.config);
      loaded = true;
    }
    const paused = s.config.paused;
    const pill = document.getElementById('statusPill');
    pill.className = paused ? 'pill paused' : 'pill';
    document.getElementById('statusText').textContent = paused ? 'Paused' : 'Watching';
    document.getElementById('pauseBtn').textContent = paused ? 'Resume' : 'Pause';

    const bar = document.getElementById('activeBar');
    if (s.active_file) {
      bar.textContent = 'Streaming: ' + s.active_file + ' ...';
      bar.classList.add('show');
    } else {
      bar.classList.remove('show');
    }

    document.getElementById('statSent').textContent = s.total_sent;
    document.getElementById('statFail').textContent = s.total_failed;
    document.getElementById('statFolders').textContent = (s.config.watch_folders || []).length;

    const hWrap = document.getElementById('historyList');
    hWrap.innerHTML = '';
    if (!s.history.length) {
      hWrap.innerHTML = '<div class="subtitle">No transfers yet. Save a clip or screenshot to see it here.</div>';
      return;
    }
    s.history.forEach(item => {
      const el = document.createElement('div');
      el.className = item.ok ? 'h-item' : 'h-item fail';
      const left = document.createElement('div');
      left.innerHTML = `<div><strong>${item.filename}</strong></div><div class="h-meta">${item.timestamp} · ${item.ok ? fmtBytes(item.bytes) + ' · ' : ''}${item.message}</div>`;
      const badge = document.createElement('span');
      badge.className = item.ok ? 'badge' : 'badge fail';
      badge.textContent = item.ok ? 'OK' : 'FAIL';
      el.append(left, badge);
      hWrap.append(el);
    });
  } catch (e) {}
}

refreshStatus(true);
setInterval(() => refreshStatus(false), 2000);
</script>
</body>
</html>
"##;
