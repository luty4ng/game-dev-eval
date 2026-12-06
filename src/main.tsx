import React, { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Compass, ArrowLeft } from 'lucide-react';
import App from './App';
import CloudApp from './CloudApp';
import { showcaseWorkspace } from '../shared/showcase';
import './styles.css';

function LocalRouter() {
  const [demo, setDemo] = useState(() => /^\/demo\/?$/.test(window.location.pathname));

  useEffect(() => {
    const onPop = () => setDemo(/^\/demo\/?$/.test(window.location.pathname));
    window.addEventListener('popstate', onPop);
    return () => window.removeEventListener('popstate', onPop);
  }, []);

  const openDemo = () => { history.pushState(null, '', '/demo'); setDemo(true); };
  const closeDemo = () => { history.pushState(null, '', '/'); setDemo(false); };

  if (demo) {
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
                <strong>公开演示模式（只读）</strong> · 预装 GPU Terrain 三模型对比、语义布点轨迹回放与 DPO/SFT/RLVR 后训练数据清洗导出。
              </span>
            </div>
            <button type="button" className="button secondary compact" onClick={closeDemo}>
              <ArrowLeft size={15} />返回本地工作区
            </button>
          </div>
        }
      />
    );
  }
  return <App onOpenShowcase={openDemo} />;
}

createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    {import.meta.env.VITE_STORAGE_MODE === 'server' ? <CloudApp /> : <LocalRouter />}
  </React.StrictMode>,
);
