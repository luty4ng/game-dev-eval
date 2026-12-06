import { useEffect, useRef, useState } from 'react';
import { Compass, Gamepad2, LogIn } from 'lucide-react';
import App from './App';
import { api } from './api';
import { defaultPreferences } from './preferences';
import type { Workspace } from './model';
import { AccountPanel } from './account';
import type { User, Profile } from '../shared/contracts';
import { showcaseWorkspace } from '../shared/showcase';

export type { User } from '../shared/contracts';

const isDemoPath = () => /^\/demo\/?$/.test(window.location.pathname);

export default function CloudApp() {
  const [demoMode, setDemoMode] = useState(isDemoPath);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [workspace, setWorkspace] = useState<Workspace | null>(null);
  const [loading, setLoading] = useState(!isDemoPath());
  const [error, setError] = useState('');
  const [settings, setSettings] = useState(false);
  const revision = useRef(0);
  const mounted = useRef(false);

  const load = async () => {
    setLoading(true); setError('');
    try {
      const session = await api<{ user: User } | null>('/auth/get-session');
      if (!session) { setProfile(null); setWorkspace(null); return; }
      const [me, result] = await Promise.all([api<Profile>('/me'), api<{ revision: number; data: Workspace }>('/workspace')]);
      revision.current = result.revision; setProfile(me); setWorkspace(result.data);
    } catch (error) { setError(error instanceof Error ? error.message : '读取失败'); }
    finally { setLoading(false); }
  };

  useEffect(() => {
    if (demoMode) return;
    if (!mounted.current) { mounted.current = true; void load(); }
  }, [demoMode]);

  useEffect(() => {
    const onPop = () => {
      const next = isDemoPath();
      setDemoMode(next);
      if (!next && !mounted.current) { mounted.current = true; void load(); }
    };
    window.addEventListener('popstate', onPop);
    return () => window.removeEventListener('popstate', onPop);
  }, []);

  const enterDemo = () => {
    history.pushState(null, '', '/demo');
    setDemoMode(true);
  };

  const exitDemo = () => {
    history.pushState(null, '', '/');
    setDemoMode(false);
    if (!mounted.current) { mounted.current = true; void load(); }
    else if (!profile) void load();
  };

  const [invite] = useState(() => new URLSearchParams(location.hash.slice(1)).get('invite') ?? '');

  if (demoMode) {
    return (
      <App
        readOnly
        initialWorkspace={showcaseWorkspace()}
        initialTab="review"
        showcaseBanner={
          <div className="showcase-banner" role="region" aria-label="公开演示横幅">
            <div>
              <Compass size={17} />
              <span>
                <strong>公开演示模式（只读）</strong> · 已预装 GPU Terrain 三模型对比、语义布点轨迹回放与 DPO/SFT/RLVR 后训练数据清洗预览，私有题库完全隔离。
              </span>
            </div>
            <button type="button" className="button primary compact" onClick={exitDemo}>
              <LogIn size={15} />登录专家账号
            </button>
          </div>
        }
      />
    );
  }

  if (loading) return <div className="auth-shell"><div className="panel" role="status">正在连接账户和题库…</div></div>;
  if (error) return <div className="auth-shell"><div className="panel"><p role="alert">{error}</p><button className="button primary" onClick={() => void load()}>重新连接</button><button className="button secondary" onClick={async () => { try { await api('/auth/sign-out', {}); location.reload(); } catch (e) { setError(String(e)); } }}>重新登录</button></div></div>;
  if (!profile || !workspace) return <Login invite={invite} onLogin={load} onOpenShowcase={enterDemo} />;

  const logout = async () => {
    if (!window.confirm('请确认题库已保存或已下载备份，再退出登录。')) return;
    try { await api('/auth/sign-out', {}); location.reload(); }
    catch (error) { window.alert(error instanceof Error ? error.message : '退出失败'); }
  };

  return <>
    <App
      key={profile.user.id}
      onOpenShowcase={enterDemo}
      remote={{
        initial: workspace,
        preferences: profile.preferences ?? defaultPreferences,
        save: async data => {
          const result = await api<{ revision: number }>('/workspace', { revision: revision.current, data }, 'PUT');
          revision.current = result.revision;
        },
        reload: async () => {
          const result = await api<{ revision: number; data: Workspace }>('/workspace');
          revision.current = result.revision; return result.data;
        },
        toolbar: <div className="account-toolbar"><button className="button secondary" onClick={() => setSettings(true)}>账户与配置 · {profile.user.name}</button><button className="text-button" onClick={() => void logout()}>退出</button></div>,
      }}
    />
    {settings && <AccountPanel user={profile.user} preferences={profile.preferences} onClose={() => setSettings(false)} onSave={(name, preferences) => setProfile({ user: { ...profile.user, name }, preferences })} />}
  </>;
}

function Login({ invite, onLogin, onOpenShowcase }: { invite: string; onLogin: () => Promise<void>; onOpenShowcase: () => void }) {
  const [register, setRegister] = useState(!!invite);
  const [token, setToken] = useState(invite);
  const [email, setEmail] = useState('');
  const [name, setName] = useState('');
  const [password, setPassword] = useState('');
  const [confirmation, setConfirmation] = useState('');
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  return (
    <main className="auth-shell">
      <section className="auth-card panel">
        <div className="auth-brand">
          <div className="brand-mark small"><Gamepad2 size={20} /></div>
          <strong>GameEval Studio</strong>
        </div>
        <h1>{register ? '接受专家邀请' : '登录评测工作台'}</h1>
        <p className="muted">使用账户同步题库、多模型评测记录、轨迹归因与后训练数据导出。</p>
        <form onSubmit={async event => {
          event.preventDefault(); setError(''); setMessage(''); setBusy(true);
          try {
            if (register) {
              if (password !== confirmation) throw new Error('两次输入的密码不一致');
              await api('/register', { token, email, name, password });
              history.replaceState(null, '', location.pathname); setToken(''); setPassword(''); setConfirmation(''); setRegister(false);
              setMessage('注册成功，请使用邮箱和密码登录。');
            } else { await api('/auth/sign-in/email', { email, password }); await onLogin(); }
          } catch (error) { setError(error instanceof Error ? error.message : '操作失败'); }
          finally { setBusy(false); }
        }}>
          {register && <>
            <label className="field"><span>邀请令牌</span><input aria-label="邀请令牌" required value={token} onChange={e => setToken(e.target.value)} autoComplete="off" maxLength={64} /><small>由管理员提供，只能使用一次，有效期 7 天。</small></label>
            <label className="field"><span>显示名称</span><input required value={name} onChange={e => setName(e.target.value)} autoComplete="name" maxLength={100} /></label>
          </>}
          <label className="field"><span>邮箱</span><input aria-label="邮箱" type="email" required value={email} onChange={e => setEmail(e.target.value)} autoComplete="username" maxLength={254} /><small>{register ? '必须与管理员邀请的邮箱一致。' : '忘记密码时，请联系管理员。'}</small></label>
          <label className="field"><span>密码</span><input aria-label="密码" type="password" required minLength={register ? 15 : 1} maxLength={128} value={password} onChange={e => setPassword(e.target.value)} autoComplete={register ? 'new-password' : 'current-password'} /><small>注册密码至少 15 个字符，建议使用独立的长密码。</small></label>
          {register && <label className="field"><span>确认密码</span><input type="password" required value={confirmation} onChange={e => setConfirmation(e.target.value)} autoComplete="new-password" maxLength={128} /></label>}
          {error && <p role="alert" className="error-text">{error}</p>}{message && <p role="status">{message}</p>}
          <button disabled={busy} className="button primary full-width">{busy ? '处理中…' : register ? '注册账户' : '登录'}</button>
        </form>
        <div className="auth-footer-actions">
          <button type="button" className="text-button" onClick={() => { setRegister(!register); setError(''); setPassword(''); }}>
            {register ? '已有账户，前往登录' : '已有邀请，注册账户'}
          </button>
          <button type="button" className="button secondary full-width" onClick={onOpenShowcase}>
            <Compass size={16} />免登录体验公开案例（Showcase）
          </button>
        </div>
        <p className="subtle-note">题库按账户隔离。旧版浏览器题库请先下载 JSON 备份，登录后手动导入。</p>
      </section>
    </main>
  );
}
