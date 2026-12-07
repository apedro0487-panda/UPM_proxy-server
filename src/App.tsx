import { useEffect, useState } from "react";
import {
  Activity, ArrowDownToLine, ArrowUpFromLine, CheckCircle2, CircleAlert,
  Globe2, LockKeyhole, Power, RefreshCw, Server, Settings2, ShieldCheck,
  Wifi, Zap
} from "lucide-react";
import { connectProxy, disconnectProxy, getEngineStatus, testEngine, validateProxyConfig, recoverOrphanedEngine } from "./services/proxyService";
import type { ProxyProfile, ProxyProtocol, EngineStatus } from "./types";

const emptyProfile: ProxyProfile = {
  name: "My Proxy", protocol: "socks", server: "", port: 50100, username: "", password: ""
};

export default function App() {
  const [profile, setProfile] = useState<ProxyProfile>(emptyProfile);
  const [status, setStatus] = useState<EngineStatus>({ running: false, message: "연결되지 않음" });
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("프록시 서버 정보를 입력하고 엔진을 확인하세요.");
  const [showPassword, setShowPassword] = useState(false);

  const refresh = async () => {
    try { setStatus(await getEngineStatus()); }
    catch (e) { setNotice(String(e)); }
  };
  useEffect(() => { void refresh(); }, []);

  const update = (key: keyof ProxyProfile, value: string | number) =>
    setProfile(p => ({ ...p, [key]: value }));

  const onConnect = async () => {
    if (!profile.server.trim() || !profile.port || profile.port < 1 || profile.port > 65535) {
      setNotice("서버 주소와 올바른 포트를 입력하세요."); return;
    }
    setBusy(true); setNotice("프록시 엔진 연결을 요청하는 중...");
    try {
      const message = await connectProxy(profile);
      setNotice(message); await refresh();
    } catch (e) { setNotice(String(e)); await refresh(); }
    finally { setBusy(false); }
  };
  const onDisconnect = async () => {
    setBusy(true); setNotice("프록시 엔진을 종료하는 중...");
    try { setNotice(await disconnectProxy()); await refresh(); }
    catch (e) { setNotice(String(e)); }
    finally { setBusy(false); }
  };

  const onRecover = async () => {
    setBusy(true);
    setNotice("UPM이 남긴 고아 sing-box 프로세스를 확인하는 중...");
    try {
      const result = await recoverOrphanedEngine();
      setNotice(result);
      await refresh();
    } catch (e) {
      setNotice(`복구 실패: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

const onTest = async () => {
  setBusy(true);
  setNotice("Checking sing-box engine...");

  try {
    const result = await testEngine();
    setNotice(`ENGINE CHECK SUCCESS: ${result}`);
  } catch (e) {
    setNotice(`ENGINE CHECK FAILED: ${String(e)}`);
  } finally {
    setBusy(false);
  }
};


  const onValidateConfig = async () => {
    if (
      !profile.server.trim() ||
      !profile.port ||
      profile.port < 1 ||
      profile.port > 65535
    ) {
      setNotice("서버 주소와 올바른 포트를 입력하세요.");
      return;
    }

    setBusy(true);
    setNotice("sing-box 설정을 검증하는 중...");

    try {
      const result = await validateProxyConfig(profile);
      setNotice(`CONFIG VALIDATION SUCCESS: ${result}`);
    } catch (e) {
      setNotice(`CONFIG VALIDATION FAILED: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };


  return <div className="app-shell">
    <aside className="sidebar">
      <div className="brand"><div className="brand-mark"><ShieldCheck size={21}/></div><div><b>UPM</b><small>UNIVERSAL PROXY</small></div></div>
      <div className="nav-label">WORKSPACE</div>
      <div className="nav-item active"><Activity size={17}/> Overview</div>
      <div className="nav-item"><Server size={17}/> Proxy server</div>
      <div className="nav-item"><Settings2 size={17}/> Settings</div>
      <div className="sidebar-bottom"><div className="secure-chip"><LockKeyhole size={15}/> Local-first configuration</div><small>Version 0.1.0 · Windows</small></div>
    </aside>

    <main className="main">
      <header className="topbar"><div><span className="eyebrow">NETWORK CONTROL CENTER</span><h1>Overview</h1></div><div className="top-right"><span className="platform-pill">Windows 10 / 11</span><div className="avatar">U</div></div></header>

      <section className="hero-card">
        <div className="hero-glow"></div>
        <div className="hero-content">
          <div className="status-line"><span className={`status-dot ${status.running ? "online" : ""}`}></span>{status.running ? "ENGINE RUNNING" : "ENGINE STOPPED"}</div>
          <h2>{status.running ? "Proxy engine is active" : "Your connection, under control."}</h2>
          <p>{status.running ? "엔진 프로세스가 실행 중입니다. 실제 외부 IP와 DNS 경로도 별도로 검증해야 합니다." : "프록시 서버를 등록하고 통합 연결을 시작하세요."}</p>
          <div className="hero-actions">
            <button className="btn-primary" onClick={onConnect} disabled={busy || status.running}><Power size={17}/>{busy ? "처리 중..." : "Connect all"}</button>
            <button className="btn-ghost" onClick={onDisconnect} disabled={busy || !status.running}><Power size={17}/> Disconnect</button>
          </div>
        </div>
        <div className="hero-art"><div className="orbit orbit-one"></div><div className="orbit orbit-two"></div><div className="core"><Globe2 size={48}/></div><div className="orbit-node node-a"><Wifi size={17}/></div><div className="orbit-node node-b"><ShieldCheck size={17}/></div><div className="orbit-node node-c"><Zap size={17}/></div></div>
      </section>

      <div className="section-heading"><div><span className="eyebrow">CONFIGURATION</span><h3>Proxy server</h3></div><span className="muted-tag">{profile.protocol === "socks" ? "SOCKS5 · TCP + UDP" : "HTTP CONNECT · TCP only"}</span></div>
      <section className="content-grid">
        <div className="panel server-panel">
          <div className="panel-title"><div className="icon-tile"><Server size={18}/></div><div><b>Server connection</b><small>SOCKS5는 TCP/UDP, HTTP CONNECT는 TCP 연결을 사용합니다.</small></div></div>
          <div className="form-grid">
            <label className="field full"><span>Profile name</span><input value={profile.name} onChange={e=>update("name",e.target.value)} placeholder="My Proxy Server"/></label>
            <label className="field"><span>Protocol</span><select value={profile.protocol} onChange={e=>update("protocol",e.target.value as ProxyProtocol)}><option value="socks">SOCKS5</option><option value="http">HTTP CONNECT (TCP)</option></select></label>
            <label className="field"><span>Port</span><input type="number" min="1" max="65535" value={profile.port} onChange={e=>update("port",Number(e.target.value))}/></label>
            <label className="field full"><span>Server hostname / IP</span><input value={profile.server} onChange={e=>update("server",e.target.value)} placeholder="proxy.example.com"/></label>
            <label className="field"><span>Username (optional)</span><input autoComplete="off" value={profile.username} onChange={e=>update("username",e.target.value)} placeholder="Username"/></label>
            <label className="field"><span>Password (optional)</span><div className="password-wrap"><input autoComplete="new-password" type={showPassword ? "text" : "password"} value={profile.password} onChange={e=>update("password",e.target.value)} placeholder="Password"/><button className="reveal" onClick={()=>setShowPassword(v=>!v)} type="button">{showPassword ? "Hide" : "Show"}</button></div></label>
          </div>
          <div className="form-note"><LockKeyhole size={15}/> 인증정보는 앱 메모리에서 sing-box 표준 입력으로 전달되며 별도 설정 파일로 저장하지 않습니다. 로그에 인증정보가 기록되지 않는지 실제 환경에서 확인하세요.</div>
          <div className="panel-actions">
  <button className="btn-secondary" onClick={onRecover} disabled={busy || status.running}>
    <RefreshCw size={15}/> Recover orphan
  </button>
  <button
    className="btn-secondary"
    onClick={onTest}
    disabled={busy}
  >
    <RefreshCw size={15}/> Check engine
  </button>

  <button
    className="btn-secondary"
    onClick={onValidateConfig}
    disabled={busy || status.running}
  >
    <ShieldCheck size={15}/> Validate config
  </button>

  <button
    className="btn-primary compact"
    onClick={onConnect}
    disabled={busy || status.running}
  >
    <Power size={15}/> Connect
  </button>
</div>
        </div>
        <div className="right-stack">
          <div className="panel status-panel"><div className="panel-title"><div className="icon-tile green"><Activity size={18}/></div><div><b>Engine status</b><small>Local process state</small></div></div><div className="status-value">{status.running ? "Running" : "Stopped"}</div><div className="status-description">{status.message}</div><div className="status-foot"><span className={`mini-dot ${status.running ? "online" : ""}`}></span>{status.running ? "Process detected" : "Waiting for connection"}</div></div>
          <div className="panel safety-panel"><div className="panel-title"><div className="icon-tile amber"><CircleAlert size={18}/></div><div><b>Safety checklist</b><small>Before global routing</small></div></div><ul><li><CheckCircle2 size={15}/> Credentials excluded from logs</li><li><CircleAlert size={15}/> Kill Switch not yet certified</li><li><CircleAlert size={15}/> DNS / IPv6 leak test pending</li></ul></div>
        </div>
      </section>
      <footer className="footer"><span>Universal Proxy Manager</span><span>{notice}</span></footer>
    </main>
  </div>;
}
