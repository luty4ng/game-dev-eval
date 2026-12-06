"""Build a self-contained, illustrated HTML usage guide for GameEval Studio 2.0.
Embeds real captured UI screenshots (optimized JPEG base64) and crisp SVG architecture diagrams.
"""
from __future__ import annotations

import base64
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SHOTS = ROOT / "docs" / "screenshots"
OUT_HTML = ROOT / "docs" / "GameEvalStudio_使用教学指南.html"


def encode_screenshot(filename: str, max_width: int = 1280) -> str:
    src = SHOTS / filename
    if not src.is_file():
        raise FileNotFoundError(f"Missing screenshot: {src}")
    with tempfile.NamedTemporaryFile(suffix=".jpg", delete=False) as tmp:
        tmp_path = Path(tmp.name)
    try:
        subprocess.run(
            [
                "ffmpeg", "-y", "-loglevel", "error",
                "-i", str(src),
                "-vf", f"scale='min({max_width},iw)':-2",
                "-q:v", "5",
                str(tmp_path),
            ],
            check=True,
        )
        b64 = base64.b64encode(tmp_path.read_bytes()).decode("ascii")
        return f"data:image/jpeg;base64,{b64}"
    finally:
        tmp_path.unlink(missing_ok=True)


imgs = {
    "login": encode_screenshot("tutorial-login.png", 1100),
    "compare": encode_screenshot("tutorial-compare.png", 1280),
    "calibration": encode_screenshot("tutorial-calibration.png", 1280),
    "trajectory": encode_screenshot("tutorial-trajectory.png", 1280),
    "ref_agent": encode_screenshot("tutorial-ref-agent.png", 1280),
    "dataset": encode_screenshot("tutorial-dataset-export.png", 1280),
    "rules": encode_screenshot("tutorial-rules.png", 1280),
    "mobile": encode_screenshot("tutorial-mobile.png", 420),
}

html = f"""<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>GameEval Studio 2.0 使用教学指南</title>
  <style>
    :root {{
      --navy: #17334c;
      --navy-soft: #254866;
      --teal: #087d88;
      --teal-dark: #06626d;
      --teal-tint: #ebf6f7;
      --bg: #f4f7f9;
      --surface: #ffffff;
      --ink: #223446;
      --muted: #5a6e80;
      --line: #d9e3eb;
      --ok: #1f6b50;
      --ok-tint: #eaf6f1;
      --warn: #875710;
      --warn-tint: #fcf4e6;
      --err: #a4313b;
      --err-tint: #fdf1f2;
      --radius: 10px;
      caret-color: var(--teal);
    }}
    * {{ box-sizing: border-box; }}
    html {{ scroll-behavior: smooth; }}
    body {{
      margin: 0;
      background: var(--bg);
      color: var(--ink);
      font: 15px/1.75 "Segoe UI Variable", "Segoe UI", "Microsoft YaHei", system-ui, sans-serif;
      text-rendering: optimizeLegibility;
    }}
    ::selection {{ background: #b8e9e7; }}
    .layout {{
      display: grid;
      grid-template-columns: 268px minmax(0, 1fr);
      min-height: 100vh;
    }}
    .toc {{
      position: sticky;
      top: 0;
      height: 100vh;
      overflow-y: auto;
      background: var(--navy);
      color: #dbe8f1;
      padding: 28px 18px 24px;
      display: flex;
      flex-direction: column;
      gap: 18px;
    }}
    .toc-brand {{
      display: flex;
      align-items: center;
      gap: 11px;
      padding: 0 6px;
    }}
    .toc-logo {{
      width: 38px;
      height: 38px;
      border-radius: 10px;
      background: #244c64;
      color: #76dedf;
      display: grid;
      place-items: center;
      flex-shrink: 0;
    }}
    .toc-brand strong {{ display: block; color: #fff; font-size: 16px; line-height: 1.25; }}
    .toc-brand small {{ display: block; color: #adc4d5; font-size: 11px; margin-top: 2px; }}
    .toc-nav {{ display: flex; flex-direction: column; gap: 3px; }}
    .toc-nav a {{
      color: #cfe0ec;
      text-decoration: none;
      font-size: 13px;
      padding: 8px 11px;
      border-radius: 7px;
      transition: background .15s, color .15s;
    }}
    .toc-nav a:hover, .toc-nav a.active {{ background: #264d67; color: #fff; }}
    .toc-meta {{
      margin-top: auto;
      border-top: 1px solid #35546b;
      padding: 14px 8px 0;
      font-size: 11.5px;
      color: #adc3d3;
      line-height: 1.7;
    }}
    main {{
      max-width: 1060px;
      width: 100%;
      min-width: 0;
      margin: 0 auto;
      padding: 36px 44px 72px;
    }}
    header.doc-hero {{
      background: var(--surface);
      border: 1px solid var(--line);
      border-radius: 12px;
      padding: 30px 32px;
      margin-bottom: 28px;
    }}
    header.doc-hero h1 {{
      margin: 0 0 10px;
      font-size: 30px;
      line-height: 1.3;
      letter-spacing: -0.02em;
      color: var(--navy);
    }}
    header.doc-hero p {{
      margin: 0 0 20px;
      max-width: 68ch;
      color: var(--muted);
    }}
    .quick-strip {{
      display: grid;
      grid-template-columns: repeat(4, minmax(0, 1fr));
      border: 1px solid var(--line);
      border-radius: 8px;
      background: #f8fbfc;
      overflow: hidden;
    }}
    .quick-strip > div {{
      padding: 12px 14px;
      border-right: 1px solid var(--line);
    }}
    .quick-strip > div:last-child {{ border-right: 0; }}
    .quick-strip span {{ display: block; font-size: 11px; color: var(--muted); }}
    .quick-strip strong {{ display: block; font-size: 15px; color: var(--navy); font-variant-numeric: tabular-nums; margin-top: 2px; }}
    section.chapter {{
      background: var(--surface);
      border: 1px solid var(--line);
      border-radius: 12px;
      padding: 28px 32px;
      margin-bottom: 24px;
      scroll-margin-top: 24px;
    }}
    section.chapter h2 {{
      margin: 0 0 8px;
      font-size: 21px;
      line-height: 1.35;
      color: var(--navy);
    }}
    section.chapter > .lead {{
      margin: 0 0 20px;
      color: var(--muted);
      max-width: 68ch;
    }}
    h3 {{
      margin: 22px 0 10px;
      font-size: 15.5px;
      color: var(--navy-soft);
    }}
    p {{ margin: 0 0 12px; max-width: 72ch; }}
    ol.steps {{
      margin: 12px 0 20px;
      padding-left: 20px;
      display: flex;
      flex-direction: column;
      gap: 9px;
      max-width: 72ch;
    }}
    ol.steps li strong {{ color: var(--navy); }}
    figure.shot {{
      margin: 18px 0 20px;
      border: 1px solid var(--line);
      border-radius: 10px;
      overflow: hidden;
      background: #f7fafc;
    }}
    figure.shot img {{
      display: block;
      width: 100%;
      height: auto;
    }}
    figure.shot.narrow img {{
      max-width: 340px;
      margin: 18px auto;
      border: 1px solid var(--line);
      border-radius: 8px;
    }}
    figure.shot figcaption {{
      padding: 11px 16px;
      border-top: 1px solid var(--line);
      background: #fff;
      font-size: 12.5px;
      color: var(--muted);
    }}
    figure.shot figcaption strong {{ color: var(--navy); }}
    figure.diagram {{
      margin: 16px 0 22px;
      border: 1px solid var(--line);
      border-radius: 10px;
      background: #fafcfd;
      padding: 18px;
      overflow-x: auto;
    }}
    figure.diagram svg {{ display: block; width: 100%; height: auto; }}
    figure.diagram figcaption {{
      margin-top: 12px;
      font-size: 12.5px;
      color: var(--muted);
      text-align: center;
    }}
    .callout {{
      border: 1px solid #b6dce2;
      background: var(--teal-tint);
      color: #1c505f;
      border-radius: 8px;
      padding: 13px 16px;
      margin: 16px 0;
      font-size: 13.5px;
    }}
    .callout.warn {{
      border-color: #ecd6ae;
      background: var(--warn-tint);
      color: var(--warn);
    }}
    .code-wrap {{
      position: relative;
      margin: 12px 0 18px;
      border: 1px solid #d5e0e8;
      border-radius: 8px;
      background: #16293b;
      color: #e6f1f8;
      overflow: hidden;
    }}
    .code-head {{
      display: flex;
      justify-content: space-between;
      align-items: center;
      padding: 7px 12px;
      background: #1d354b;
      font-size: 11.5px;
      color: #a9c3d7;
    }}
    .copy-btn {{
      border: 1px solid #416582;
      background: #23435e;
      color: #e2eff8;
      border-radius: 5px;
      padding: 3px 10px;
      font-size: 11px;
      cursor: pointer;
    }}
    .copy-btn:hover {{ background: var(--teal); border-color: var(--teal); color: #fff; }}
    pre {{
      margin: 0;
      padding: 14px 16px;
      overflow-x: auto;
      font: 13px/1.65 Consolas, "Cascadia Code", monospace;
    }}
    code {{
      font-family: Consolas, "Cascadia Code", monospace;
      font-size: 0.92em;
      background: #edf3f7;
      color: #1c4e61;
      padding: 1px 5px;
      border-radius: 4px;
    }}
    pre code {{ background: none; color: inherit; padding: 0; }}
    .table-wrap {{ width: 100%; overflow-x: auto; margin: 14px 0 18px; }}
    table.spec {{
      width: 100%;
      border-collapse: collapse;
      font-size: 13px;
    }}
    table.spec th, table.spec td {{
      padding: 10px 12px;
      border-bottom: 1px solid #e4ecf2;
      text-align: left;
      vertical-align: top;
    }}
    table.spec th {{
      background: #f5f9fb;
      color: #425a6e;
      font-weight: 600;
      font-size: 12px;
    }}
    .pill {{
      display: inline-block;
      padding: 2px 7px;
      border-radius: 4px;
      font-size: 11px;
      font-weight: 600;
    }}
    .pill.ok {{ background: var(--ok-tint); color: var(--ok); }}
    .pill.warn {{ background: var(--warn-tint); color: var(--warn); }}
    .pill.err {{ background: var(--err-tint); color: var(--err); }}
    .two-col {{
      display: grid;
      grid-template-columns: minmax(0, 1.3fr) minmax(0, 0.9fr);
      gap: 20px;
      align-items: start;
    }}
    .two-col > * {{ min-width: 0; }}
    .code-wrap {{ max-width: 100%; }}
    figure.shot.narrow img {{ width: 100%; max-width: 340px; }}
    details.faq {{
      border: 1px solid var(--line);
      border-radius: 8px;
      padding: 12px 16px;
      margin-bottom: 10px;
      background: #fafcfd;
    }}
    details.faq summary {{
      cursor: pointer;
      font-weight: 600;
      color: var(--navy);
    }}
    details.faq p {{ margin: 10px 0 0; font-size: 13.5px; color: var(--muted); }}
    footer {{
      text-align: center;
      color: var(--muted);
      font-size: 12px;
      padding-top: 12px;
    }}
    @media (max-width: 980px) {{
      .layout {{ grid-template-columns: 1fr; }}
      .toc {{ position: static; height: auto; padding: 18px; }}
      .toc-nav {{ flex-direction: row; flex-wrap: wrap; }}
      main {{ padding: 20px 16px 48px; }}
      header.doc-hero, section.chapter {{ padding: 20px 18px; }}
      .quick-strip {{ grid-template-columns: repeat(2, minmax(0, 1fr)); }}
      .two-col {{ grid-template-columns: 1fr; }}
    }}
    @media (prefers-reduced-motion: reduce) {{
      html {{ scroll-behavior: auto; }}
      * {{ transition: none !important; }}
    }}
  </style>
</head>
<body>
  <div class="layout">
    <aside class="toc" aria-label="文档目录">
      <div class="toc-brand">
        <div class="toc-logo" aria-hidden="true">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" y1="11" x2="10" y2="11"/><line x1="8" y1="9" x2="8" y2="13"/><line x1="15" y1="12" x2="15.01" y2="12"/><line x1="18" y1="10" x2="18.01" y2="10"/><path d="M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z"/></svg>
        </div>
        <div>
          <strong>GameEval Studio</strong>
          <small>v2.0 灰度测试使用指南</small>
        </div>
      </div>
      <nav class="toc-nav">
        <a href="#overview">1. 平台定位与全链路闭环</a>
        <a href="#quickstart">2. 三种使用模式与快速进入</a>
        <a href="#authoring">3. 编写可复现的评测题目</a>
        <a href="#compare">4. 多模型对比与 Failure Mode</a>
        <a href="#calibration">5. 自动评测与人机一致性校准</a>
        <a href="#trajectory">6. Agent 轨迹回放与排错</a>
        <a href="#dataset">7. SFT / DPO / RLVR 数据导出</a>
        <a href="#cli-unity">8. Python Runner 与 Unity 探针</a>
        <a href="#ops-faq">9. 灰度运维与常见问题</a>
      </nav>
      <div class="toc-meta">
        后端引擎：Rust（Axum + SQLx + Argon2id）<br />
        数据存储：PostgreSQL 16（单容器零 Node 运行时）<br />
        文档性质：离线单文件 · 可直接分发灰度用户
      </div>
    </aside>

    <main>
      <header class="doc-hero" id="overview">
        <h1>GameEval Studio 2.0 使用教学指南</h1>
        <p>面向游戏开发专家、大模型评测工程师与灰度测试用户的完整操作手册。手把手带你走通「<strong>出题冻结 → 自动化多维打分 → 人机校准与轨迹归因 → 后训练数据集清洗导出</strong>」生产闭环。</p>
        <div class="quick-strip">
          <div><span>核心后端</span><strong>Rust + PostgreSQL 16</strong></div>
          <div><span>免登录体验入口</span><strong>/demo 只读 Showcase</strong></div>
          <div><span>自动评测通道</span><strong>编译 + VLM + LLM</strong></div>
          <div><span>后训练数据格式</span><strong>DPO · SFT · RLVR</strong></div>
        </div>
      </header>

      <section class="chapter">
        <h2>1. 全链路闭环：一张图看懂平台如何运转</h2>
        <p class="lead">GameEval Studio 将专家规则沉淀、自动化验证、过程轨迹归因与后训练数据清洗串成一条可复现、可审计的工程管线。</p>
        <figure class="diagram">
          <svg viewBox="0 0 980 190" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="GameEval Studio 端到端闭环架构图">
            <defs>
              <marker id="arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
                <path d="M 0 1 L 10 5 L 0 9 z" fill="#087d88"/>
              </marker>
            </defs>
            <rect x="8" y="24" width="166" height="118" rx="9" fill="#ffffff" stroke="#b9ccd9" stroke-width="1.5"/>
            <rect x="8" y="24" width="166" height="30" rx="9" fill="#17334c"/>
            <text x="91" y="44" text-anchor="middle" fill="#ffffff" font-size="12" font-weight="600">1. 专家出题与冻结</text>
            <text x="22" y="76" fill="#223446" font-size="11.5">• 6 类游戏领域模板</text>
            <text x="22" y="96" fill="#223446" font-size="11.5">• 权重闭合 &amp; 硬门槛 Gate</text>
            <text x="22" y="116" fill="#223446" font-size="11.5">• agent/ 与 expert/ 隔离</text>

            <line x1="176" y1="83" x2="230" y2="83" stroke="#087d88" stroke-width="2" marker-end="url(#arrow)"/>
            <text x="203" y="72" text-anchor="middle" fill="#06626d" font-size="10.5">冻结 ZIP</text>

            <rect x="234" y="24" width="176" height="118" rx="9" fill="#ffffff" stroke="#b9ccd9" stroke-width="1.5"/>
            <rect x="234" y="24" width="176" height="30" rx="9" fill="#087d88"/>
            <text x="322" y="44" text-anchor="middle" fill="#ffffff" font-size="12" font-weight="600">2. Python 自动评测器</text>
            <text x="248" y="76" fill="#223446" font-size="11.5">• SHA-256 校验防篡改</text>
            <text x="248" y="96" fill="#223446" font-size="11.5">• Unity 编译 &amp; 性能探针</text>
            <text x="248" y="116" fill="#223446" font-size="11.5">• VLM 视觉 + LLM 代码评</text>

            <line x1="412" y1="83" x2="466" y2="83" stroke="#087d88" stroke-width="2" marker-end="url(#arrow)"/>
            <text x="439" y="72" text-anchor="middle" fill="#06626d" font-size="10.5">eval-run</text>

            <rect x="470" y="24" width="194" height="118" rx="9" fill="#ffffff" stroke="#b9ccd9" stroke-width="1.5"/>
            <rect x="470" y="24" width="194" height="30" rx="9" fill="#17334c"/>
            <text x="567" y="44" text-anchor="middle" fill="#ffffff" font-size="12" font-weight="600">3. 对比看板 &amp; 轨迹归因</text>
            <text x="484" y="76" fill="#223446" font-size="11.5">• 模型 × 7 维度横向矩阵</text>
            <text x="484" y="96" fill="#223446" font-size="11.5">• AI 预评采纳 &amp; 人机一致率</text>
            <text x="484" y="116" fill="#223446" font-size="11.5">• Step 级 Failure Mode 定位</text>

            <line x1="666" y1="83" x2="720" y2="83" stroke="#087d88" stroke-width="2" marker-end="url(#arrow)"/>
            <text x="693" y="72" text-anchor="middle" fill="#06626d" font-size="10.5">清洗过滤</text>

            <rect x="724" y="24" width="248" height="118" rx="9" fill="#ebf6f7" stroke="#087d88" stroke-width="1.5"/>
            <rect x="724" y="24" width="248" height="30" rx="9" fill="#06626d"/>
            <text x="848" y="44" text-anchor="middle" fill="#ffffff" font-size="12" font-weight="600">4. 后训练数据闭环导出</text>
            <text x="738" y="76" fill="#17334c" font-size="11.5">• DPO 偏好对（chosen vs rejected）</text>
            <text x="738" y="96" fill="#17334c" font-size="11.5">• SFT 多轮轨迹（自动剔除死循环）</text>
            <text x="738" y="116" fill="#17334c" font-size="11.5">• GRPO / RLVR 二值门槛 + 连续权重</text>

            <rect x="8" y="156" width="964" height="26" rx="6" fill="#edf3f7"/>
            <text x="490" y="173" text-anchor="middle" fill="#465e73" font-size="11.5">底层存储与安全边界：Rust（Axum + SQLx）单二进制服务 · PostgreSQL 16 行锁并发控制 · Argon2id + HMAC Cookie · /demo 只读隔离</text>
          </svg>
          <figcaption>图 1：GameEval Studio 2.0 端到端评测与后训练数据生产闭环</figcaption>
        </figure>
      </section>

      <section class="chapter" id="quickstart">
        <h2>2. 三种使用模式与快速进入</h2>
        <p class="lead">根据你的角色（灰度试用者、评测专家、或离线单机用户），选择对应入口即可 10 秒内开始使用。</p>
        <div class="table-wrap"><table class="spec">
          <thead>
            <tr><th>模式</th><th>访问入口</th><th>适用人群与数据存储</th></tr>
          </thead>
          <tbody>
            <tr>
              <td><span class="pill ok">公开 Showcase 模式</span></td>
              <td>直接打开 <code>/demo</code> 或在登录页点击「免登录体验公开案例」</td>
              <td>外部体验者、面试官、新加入的灰度成员。只读预装 3 道完整真实案例，不产生任何未登录报错，私有题库完全隔离。</td>
            </tr>
            <tr>
              <td><span class="pill warn">服务端账户版（生产推荐）</span></td>
              <td>打开部署地址 <code>/</code>，使用管理员提供的邀请链接注册并登录</td>
              <td>团队灰度测试与正式评测。题库保存在 Rust + PostgreSQL 16 服务端，按账户隔离，支持跨设备乐观锁并发冲突检测。</td>
            </tr>
            <tr>
              <td><span class="pill">本地单机模式</span></td>
              <td>本地执行 <code>npm run dev</code> 访问 <code>http://127.0.0.1:5173</code></td>
              <td>个人快速出题草稿，保存在浏览器 <code>localStorage</code>，支持随时导出工作区 JSON 备份并迁移到服务端账户版。</td>
            </tr>
          </tbody>
        </table></div>
        <figure class="shot">
          <img src="{imgs['login']}" alt="GameEval Studio 登录与 Showcase 入口界面" />
          <figcaption><strong>图 2：账户登录页与免登录 Showcase 入口。</strong>新用户拿到管理员邀请链接（<code>/#invite=...</code>）后可完成注册；点击下方「免登录体验公开案例」可直接进入 <code>/demo</code> 浏览全部功能。</figcaption>
        </figure>
      </section>

      <section class="chapter" id="authoring">
        <h2>3. 编写可复现的评测题目（任务设定 → 需求 → 规则 → 冻结）</h2>
        <p class="lead">好的评测题必须满足三个硬原则：需求可观察、评分标准可解释、运行环境可复现。</p>
        <ol class="steps">
          <li><strong>从模板起草：</strong>点击左侧「新建评测任务」，在 6 类游戏领域（玩法逻辑、图形与地形、战斗与 AI、游戏 UI、性能优化、完整小游戏）中选择一项，自动生成互相关联的 5 条初始需求与 5 条规则。</li>
          <li><strong>替换真实环境参数：</strong>在「任务设定」页把示例占位文字替换为真实的仓库基线（Commit SHA）、场景入口路径与测试机配置，避免不同 Agent 跑在模糊环境中。</li>
          <li><strong>完善需求与 0–4 分锚点：</strong>在「评测规则」页为每条规则关联需求 ID、选择评测方法（自动化运行 / 性能采样 / 视觉检查 / 静态检查 / 专家试玩）、分配权重并写明 0–4 分行为锚点。<strong>必须至少设置 1 条「可运行性」硬门槛（Gate）且全部权重之和等于 100。</strong></li>
          <li><strong>利用右侧「交付前检查」定位遗漏：</strong>右侧面板实时扫描缺项、重复 ID、悬空关联与权重偏差，点击任意问题项即可自动跳转并聚焦到对应输入框。</li>
          <li><strong>冻结并分离交付：</strong>质量检查显示「标准已就绪」后，在「版本与导出」填写确认专家与说明并冻结为 <code>v1</code>。下载完整 ZIP 后，<strong>只把 <code>agent/</code> 目录交给被测模型</strong>，<code>expert/</code> 私有规则必须隔离保管。</li>
        </ol>
        <figure class="shot">
          <img src="{imgs['rules']}" alt="评测规则编辑与右侧交付前质量检查面板" />
          <figcaption><strong>图 3：评测规则与右侧实时质检面板。</strong>每条规则明确标出权重、硬门槛 Gate 标记与私有/公开范围；右侧面板实时汇总需求覆盖率与 100% 权重闭合状态。</figcaption>
        </figure>
        <div class="callout warn">
          <strong>防泄漏边界：</strong>ZIP 内的 <code>manifest.json</code> 记录了所有文件的 SHA-256 摘要。切勿将完整 ZIP 放入被测 Agent 的工作目录，否则会泄漏 <code>expert/rubric.private.json</code> 中的私有评分细则。
        </div>
      </section>

      <section class="chapter" id="compare">
        <h2>4. 多模型横向对比与 Failure Mode 失败归因</h2>
        <p class="lead">进入「专家试评」页即可在多模型对比矩阵、失败模式分布和固定机位视觉证据之间一键切换，快速定位模型能力短板。</p>
        <ol class="steps">
          <li><strong>模型 × 维度对比矩阵：</strong>顶部自动按加权总分排序（支持任意切换对比基线模型），高亮各维度最高分（绿）与最低分（红），并直接展示是否触发硬门槛失败、轨迹步数与人机一致率。</li>
          <li><strong>Failure Mode 失败归因分布：</strong>内置规划层、工具与执行层、引擎专业层共 12 类游戏 Agent 高频错误标签。统计条下方附带可点击的定位标签（如 <code>gpt-5.6-luna · Step #4</code>），<strong>点击后直接跳转至轨迹回放器并高亮对应步骤</strong>。</li>
          <li><strong>多模型固定机位视觉证据并排对比：</strong>无需翻找散落文件夹，直接在看板底部并排对照不同模型的 Normal / LOD / Far 渲染画面，一眼看出 Luna 的环带亮缝、Terra 的稳定过渡与 Sol 的 7 级层次。</li>
          <li><strong>一键导出对比分析报告：</strong>点击右上角「导出对比报告」即可生成包含对比表格、失败模式占比与人机一致率的完整 Markdown 文档，直接贴入评审周报或飞书文档。</li>
        </ol>
        <figure class="shot">
          <img src="{imgs['compare']}" alt="GPU Driven Terrain 三模型对比看板与视觉证据" />
          <figcaption><strong>图 4：GPU Driven Terrain（Sol / Terra / Luna）多模型横向对比看板。</strong>矩阵、Failure Mode 分布条形图与固定机位渲染截图同屏呈现，所有数值采用等宽对齐（tabular-nums）便于扫读。</figcaption>
        </figure>
      </section>

      <section class="chapter" id="calibration">
        <h2>5. 自动化评测导入与人机一致性校准</h2>
        <p class="lead">通过 Python 评测器 <code>game-eval-runner</code> 生成 <code>eval-run.json</code> 后，在平台内与专家打分并排对照，用量化指标验证 AI Judge 的可靠性。</p>
        <ol class="steps">
          <li>点击「导入自动评测 JSON」上传 <code>eval-run.json</code>，系统会严格校验规则 ID 匹配度并自动创建一个 <code>auto</code> Run。</li>
          <li>切换到「单 Run 校准打分」子视图，每条规则上方都会显示 <strong>AI 预评卡片</strong>（包含 Verifier 通道如 <code>unity_exec</code> / <code>vlm_judge</code> / <code>llm_judge</code>、建议分、置信度、判断理由与检出的具体缺陷）。</li>
          <li>点击顶部「一键采纳高置信 AI 预评（≥80%）」可快速填充未评项，专家只需重点复核低置信度或边界争议项，手动点击 0–4 分按钮进行覆写。</li>
          <li>面板右上角会实时刷新 <strong>人机校准一致率</strong>：<code>Exact Match（完全一致率）</code>、<code>±1 一致率</code> 与 <code>MAE（平均绝对偏差）</code>，证明自动化 Judge 是否具备大规模评测可信度。</li>
        </ol>
        <figure class="shot">
          <img src="{imgs['calibration']}" alt="单 Run 人机校准与一致率视图" />
          <figcaption><strong>图 5：单 Run 校准打分与人机一致率统计。</strong>顶部实时汇总加权总分、硬门槛判定与 Exact / ±1 / MAE 校准指标；下方支持绑定 Failure Mode 标签并一键跳回对应轨迹步。</figcaption>
        </figure>
      </section>

      <section class="chapter" id="trajectory">
        <h2>6. Agent 轨迹回放与 Step 级排错</h2>
        <p class="lead">不仅看最终分数，更看 Agent 的思考、工具调用、报错死循环与自我修复全过程。</p>
        <ol class="steps">
          <li>切换到「轨迹回放」子视图，顶部 5 项过程指标卡片一目了然：<strong>总步数、工具成功率、重复循环率（Loop Rate）、首错自修复率（Self-Correction Rate）、Token 与耗时</strong>。</li>
          <li>使用筛选胶囊快速过滤「仅报错」「工具调用」「带截图」或「已标归因」的步骤；超长终端输出默认折叠，点击即可展开完整日志。</li>
          <li>每一步右上角提供「标记归因」按钮，可直接把失败模式（如「编译报错死循环」「空间语义约束违背」）精确绑定到该 <code>Step #N</code>。</li>
        </ol>
        <figure class="shot">
          <img src="{imgs['trajectory']}" alt="Luna 轨迹回放与报错步高亮" />
          <figcaption><strong>图 6：从 Failure Mode 一键跳转并高亮 Step #4。</strong>Step #2 与 #3 触发相同的 <code>SHADER:SAMPLE_TEXTURE2D_LOD</code> 报错（被自动计入循环率），Step #4 补全头文件后编译恢复，并锚定了 LOD 接缝归因标签。</figcaption>
        </figure>

        <h3>案例：Unity 语义布点 Reference Agent 的自修复闭环</h3>
        <p>内置的 <code>ref_agent</code> 演示了完整的 <strong>Task Planner → Working Memory → Tool Use → Spatial Probe</strong> 多轮迭代：第 1 轮放置摊位后探针检出与静态路灯穿模（<code>AABB_OVERLAP</code>），Working Memory 记录障碍包围盒并自动计算安全外移坐标，第 2 轮一次性通过全部空间与语义断言。</p>
        <figure class="shot">
          <img src="{imgs['ref_agent']}" alt="Unity 语义布点 Reference Agent 轨迹回放" />
          <figcaption><strong>图 7：语义布点 Reference Agent 过程指标与时间线。</strong>顶部显示重复循环率 <code>0.0%</code>、首错自修复率 <code>100.0%</code>，Step #2 检出碰撞后经 Working Memory 在后续步骤完成自修复。</figcaption>
        </figure>
      </section>

      <section class="chapter" id="dataset">
        <h2>7. 评测驱动后训练：SFT / DPO / GRPO(RLVR) 数据清洗导出</h2>
        <p class="lead">在「版本与导出」Tab 中，把积累的高信度评测结果直接转化为符合 LLaMA-Factory / TRL / verl 规范的后训练数据集。</p>
        <div class="table-wrap"><table class="spec">
          <thead>
            <tr><th>导出格式</th><th>输出文件</th><th>核心清洗与构造规则</th></tr>
          </thead>
          <tbody>
            <tr>
              <td><strong>DPO / Preference</strong></td>
              <td><code>dpo.jsonl</code></td>
              <td>同一任务下多 Run 自动两两配对 <code>&#123;prompt, chosen, rejected, meta&#125;</code>；过滤未过硬门槛的 chosen、得分差 &lt; Δ 的弱对比对，按内容哈希去重。</td>
            </tr>
            <tr>
              <td><strong>SFT 多轮轨迹</strong></td>
              <td><code>sft_trajectory.jsonl</code></td>
              <td>筛选高分 Run 的多轮轨迹，自动剔除连续重复报错死循环步并截断超长无意义 stdout，输出标准 OpenAI <code>messages</code> + <code>tool_calls</code> 格式。</td>
            </tr>
            <tr>
              <td><strong>GRPO / RLVR 任务</strong></td>
              <td><code>rlvr_tasks.jsonl</code></td>
              <td>拆分为 <code>binary_gate_verifiers</code>（二值硬门槛奖励）与 <code>shaped_reward_rubric</code>（细粒度连续权重奖励），适配强化学习可验证奖励管线。</td>
            </tr>
          </tbody>
        </table></div>
        <figure class="shot">
          <img src="{imgs['dataset']}" alt="后训练数据集清洗漏斗与 JSONL 预览" />
          <figcaption><strong>图 8：后训练数据集导出面板。</strong>在线调节最低分阈值、DPO 最小分差 Δ 与清洗开关时，下方漏斗计数与前 3 条 JSONL 预览实时刷新；支持一键下载 <code>.jsonl</code> 与配套 <code>data_card.md</code>。</figcaption>
        </figure>
      </section>

      <section class="chapter" id="cli-unity">
        <h2>8. Python 自动化评测器与 Unity 探针集成命令</h2>
        <p class="lead">灰度测试团队可将仓库内 <code>eval-runner/</code> 接入 CI 或本地评测机，配合独立 Unity 示例仓库 <a href="https://github.com/luty4ng/game-dev-eval-unity-examples" target="_blank" rel="noreferrer"><code>game-dev-eval-unity-examples</code></a> 实现全自动批跑与轨迹入库。</p>

        <div class="code-wrap">
          <div class="code-head"><span>PowerShell / Bash · 校验冻结包并执行 3 级自动评测</span><button class="copy-btn" data-copy>复制命令</button></div>
          <pre><code>cd eval-runner

# 1. 校验 Studio 导出的冻结 ZIP（任意 1 字节篡改都会拒绝执行）
python -m runner.cli validate-pkg path/to/frozen-package.zip

# 2. 执行编译探针 + VLM 视觉 + LLM 代码评判（离线演示加 --mock；实网配置 OPENAI_API_KEY）
python -m runner.cli grade --pkg path/to/frozen-package.zip --submission path/to/submission --model-id gpt-5.6-sol --out eval-run.json --mock</code></pre>
        </div>

        <div class="code-wrap">
          <div class="code-head"><span>PowerShell / Bash · 转换 Agent 日志、运行语义布点 Agent 与批量导出数据集</span><button class="copy-btn" data-copy>复制命令</button></div>
          <pre><code># 将 OpenAI / Claude Code / Codex 会话日志转为标准 trajectory.jsonl
python -m runner.cli adapt-trajectory --format claude --in session.jsonl --out trajectory.jsonl

# 运行 Unity 语义布点 Reference Agent（产出 trajectory.jsonl + probe_metrics.json + layout_result.json）
python -m runner.cli run-ref-agent --out-dir ./out/semantic-run

# 从工作区备份 JSON 批量清洗导出 DPO / SFT / RLVR 数据集
python -m runner.cli export-dataset --in workspace-backup.json --format dpo --min-score 75 --min-gap 8 --out dpo.jsonl</code></pre>
        </div>

        <div class="callout">
          <strong>Unity 轻量化探针仓库（<code>game-dev-eval-unity-examples</code>）：</strong>配套 Unity 6 示例工程已独立托管于 <code>https://github.com/luty4ng/game-dev-eval-unity-examples</code>（独立程序集 <code>GameDevEval.Benchmarks</code>），包含 URP 卡通溶解 Shader 探针、响应式 UI 防重叠探针、500 实体 GC=0 与 DrawCall 性能探针及空间防穿模探针，统一输出标准 <code>probe_metrics.json</code>。
        </div>
      </section>

      <section class="chapter" id="ops-faq">
        <h2>9. 灰度测试运维、移动端适配与常见问题</h2>
        <p class="lead">新版后端已全面升级为 Rust（Axum + SQLx + Argon2id）单二进制容器，启动快、内存占用低，且适配桌面与移动端复核。</p>
        <div class="two-col">
          <div>
            <h3>生产容器启动与运维命令</h3>
            <div class="code-wrap">
              <div class="code-head"><span>Docker Compose · Rust 单二进制生产部署</span><button class="copy-btn" data-copy>复制命令</button></div>
              <pre><code>docker compose -f compose.yaml -f compose.traefik.yaml build app
docker compose -f compose.yaml -f compose.traefik.yaml up -d db
docker compose -f compose.yaml -f compose.traefik.yaml run --rm -T app migrate
python3 scripts/account-input.py admin | docker compose -f compose.yaml -f compose.traefik.yaml run --rm -T app admin
docker compose -f compose.yaml -f compose.traefik.yaml up -d app</code></pre>
            </div>

            <h3>常见问题排查</h3>
            <details class="faq" open>
              <summary>多设备同时编辑提示「题库已在其他设备更新（409 冲突）」怎么办？</summary>
              <p>这是 Rust 后端 PostgreSQL 行锁乐观并发保护生效的表现，防止静默覆盖同事或另一台设备的改动。请先点击横幅中的「备份当前题库」下载本地 JSON，再点击「载入最新数据」同步服务端最新版本。</p>
            </details>
            <details class="faq">
              <summary>为什么冻结后的版本不能修改或删除历史快照？</summary>
              <p>为了保证评测基准可追溯，Rust 后端在每次保存时都会逐一比对已冻结版本数组，拒绝任何历史快照篡改（返回 400）。如需调整标准，请在当前草稿中修改并冻结为下一个版本（如 v2），或复制为新任务。</p>
            </details>
            <details class="faq">
              <summary>从旧版 Node.js + Better Auth 升级到 Rust 后端需要重置用户密码吗？</summary>
              <p>不需要。Rust 后端保留 100% 兼容的 PostgreSQL 表结构，并对旧版 Better Auth 的 <code>scrypt</code> 密码哈希提供无缝校验；用户首次登录成功后，后端会在后台自动将密码透明升级为 OWASP 推荐的 Argon2id 哈希。</p>
            </details>
            <details class="faq">
              <summary>为什么不能把高清原图直接塞进工作区 JSON？</summary>
              <p>服务端单次保存上限为 10 MB，过多原图 Base64 会触发 413 拒绝。评测截图应存放于静态资源路径（如 <code>public/showcase/</code>）或压缩为单张 &lt; 40 KB 的缩略图引用。</p>
            </details>
          </div>

          <figure class="shot narrow">
            <img src="{imgs['mobile']}" alt="375px 移动端响应式界面效果" />
            <figcaption><strong>图 9：移动端（375px）零横向溢出适配。</strong>灰度测试成员可在手机端随时查阅公开 Showcase 案例、任务详情与多模型对比数据。</figcaption>
          </figure>
        </div>
      </section>

      <footer>
        GameEval Studio 2.0 · Rust + React + Python 自动化游戏 Agent 评测与后训练数据闭环平台
      </footer>
    </main>
  </div>

  <script>
    document.querySelectorAll('[data-copy]').forEach(btn => {{
      btn.addEventListener('click', async () => {{
        const code = btn.closest('.code-wrap')?.querySelector('code')?.textContent ?? '';
        try {{
          await navigator.clipboard.writeText(code);
          const prev = btn.textContent;
          btn.textContent = '已复制';
          setTimeout(() => {{ btn.textContent = prev; }}, 1600);
        }} catch {{
          btn.textContent = '请手动复制';
        }}
      }});
    }});
  </script>
</body>
</html>
"""

OUT_HTML.write_text(html, encoding="utf-8")
print(f"Generated {OUT_HTML} ({OUT_HTML.stat().st_size:,} bytes)")
