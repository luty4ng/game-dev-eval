# game-dev-eval

[![Rust](https://img.shields.io/badge/Backend-Rust%20Axum%20%2B%20SQLx-087d88)](#生产容器部署rust--postgresql-16)
[![React](https://img.shields.io/badge/Frontend-React%2019%20%2B%20Vite%208-254866)](#本地单机模式)
[![Python](https://img.shields.io/badge/Runner-Python%203.11%2B-3572A5)](#python-自动化评测器与-reference-agent)
[![Unity Examples](https://img.shields.io/badge/Unity%20Examples-game--dev--eval--unity--examples-17334c)](https://github.com/luty4ng/game-dev-eval-unity-examples)

面向游戏开发 Coding Agent 的**评测内容工作台、多模型对比与轨迹归因、以及后训练数据（SFT / DPO / GRPO-RLVR）闭环平台**（GameEval Studio 2.0 + Python `eval-runner`）。

> [!TIP]
> - 灰度测试用户与评测专家可直接查看离线图文手册：[GameEval Studio 2.0 使用教学指南（HTML）](docs/GameEvalStudio_使用教学指南.html)。
> - 配套的 Unity 6 GPU Driven Terrain（`Luna` / `Terra` / `Sol`）三模型实现与 4 套轻量化引擎探针工程已独立拆分为单独仓库：**[luty4ng/game-dev-eval-unity-examples](https://github.com/luty4ng/game-dev-eval-unity-examples)**。

---

## 核心闭环架构

```mermaid
flowchart LR
  Author["1. 专家出题与冻结\n6 类模板 · 权重闭合 · 硬门槛"] -->|agent/ 与 expert/ 隔离 ZIP| Runner["2. Python eval-runner\nSHA-256 · 编译探针 · VLM · LLM"]
  Runner -->|eval-run.json + trajectory.jsonl| Analyze["3. 多模型对比与轨迹回放\n人机一致率 · Step 级 Failure Mode"]
  Analyze -->|清洗漏斗 · 去重过滤| Export["4. 后训练数据导出\nDPO · SFT · GRPO(RLVR)"]
  Unity["Unity 示例工程仓库\ngame-dev-eval-unity-examples"] <-->|probe_metrics.json + 截图| Runner
```

| 模块 | 目录 | 技术栈与职责 |
| --- | --- | --- |
| **Rust 生产后端** | `backend/` | Tokio + Axum 0.8 + SQLx 0.8 + Argon2id（向后兼容旧版 scrypt 并透明升级）+ PostgreSQL 16 行锁事务、HMAC-SHA256 会话 Cookie、限流、单二进制 CLI（`serve` / `migrate` / `admin` / `reset-password` / `healthcheck`） |
| **React 评测工作台** | `src/` · `shared/` | React 19 + Vite 8 + TypeScript；支持出题质检、冻结快照、多模型 × 7 维度对比矩阵、12 类 Failure Mode 归因、Agent 轨迹回放、AI 预评人机校准、SFT/DPO/RLVR 清洗导出与 `/demo` 免登录只读 Showcase |
| **Python 评测器与 Agent** | `eval-runner/` | 冻结 ZIP SHA-256 校验、Unity/`dotnet` 编译与 `probe_metrics.json` 确定性评判、VLM 视觉评判、LLM 代码评判（支持 `--mock` 离线模式）、OpenAI/Claude/Codex 轨迹适配器、Unity 语义布点 Reference Agent |
| **Unity 示例题库（独立仓库）** | [game-dev-eval-unity-examples](https://github.com/luty4ng/game-dev-eval-unity-examples) | Unity `6000.5.5f1` URP GPU 地形三模型实测工程（`Sol 94.8` / `Terra 81.8` / `Luna 75.0`）与 Shader / UI / 性能 / 语义布点自动化探针 |

---

## 界面预览

| 多模型横向对比、失败归因与视觉证据 | Agent 轨迹回放与 Step 级排错 | SFT / DPO / RLVR 清洗导出漏斗 |
| --- | --- | --- |
| ![多模型对比看板](docs/screenshots/tutorial-compare.png) | ![轨迹回放器](docs/screenshots/tutorial-trajectory.png) | ![后训练数据导出](docs/screenshots/tutorial-dataset-export.png) |

---

## 快速开始

### 本地单机模式

需要 Node.js `22.12+`：

```bash
npm ci --registry=https://registry.npmjs.org
npm run dev
```

- 打开 `http://127.0.0.1:5173/` 使用浏览器本地工作区（`localStorage`）。
- 打开 `http://127.0.0.1:5173/demo` 免登录体验预装真实数据的公开只读 Showcase。

### 生产容器部署（Rust + PostgreSQL 16）

多阶段 [Dockerfile](Dockerfile) 将前端静态产物与 Rust Release 单二进制（约 4.6 MB）打包至最小 `debian:bookworm-slim` 镜像（**生产容器不含 Node.js**）：

```bash
# 1. 复制 .env.example 生成包含独立密钥的 .env（或使用 deploy/configure.py）
# 2. 构建镜像、启动 PostgreSQL 16、执行迁移与首个管理员初始化
docker compose -f compose.yaml -f compose.traefik.yaml build app
docker compose -f compose.yaml -f compose.traefik.yaml up -d db
docker compose -f compose.yaml -f compose.traefik.yaml run --rm -T app migrate
python3 scripts/account-input.py admin | docker compose -f compose.yaml -f compose.traefik.yaml run --rm -T app admin
docker compose -f compose.yaml -f compose.traefik.yaml up -d app
```

> [!IMPORTANT]
> 无公网域名时可采用 SSH 隧道模式（`ACCESS_MODE=ssh`、`APP_URL=http://127.0.0.1:3000`，仅加载 `compose.yaml`）。完整部署、备份恢复与密码重置步骤见 [SERVER-DEPLOYMENT.md](docs/SERVER-DEPLOYMENT.md)。

### Python 自动化评测器与 Reference Agent

需要 Python `3.11+`：

```bash
cd eval-runner

# 1. 校验冻结评测包 SHA-256（篡改任意字节将拒绝执行）
python -m runner.cli validate-pkg path/to/frozen-package.zip

# 2. 执行 3 级 Verifier（编译探针 + VLM 视觉 + LLM 代码）输出 eval-run.json
python -m runner.cli grade --pkg path/to/frozen-package.zip --submission path/to/submission --model-id gpt-5.6-sol --out eval-run.json --mock

# 3. 转换 OpenAI / Claude Code / Codex 日志为标准 trajectory.jsonl
python -m runner.cli adapt-trajectory --format claude --in session.jsonl --out trajectory.jsonl

# 4. 运行 Unity 语义布点 Reference Agent（规划 -> 碰撞检测 -> Working Memory -> 自修复闭环）
python -m runner.cli run-ref-agent --out-dir ./out/semantic-agent

# 5. 从工作区备份批量导出清洗后的 DPO / SFT / RLVR 数据集
python -m runner.cli export-dataset --in workspace-backup.json --format dpo --min-score 75 --min-gap 8 --out dpo.jsonl
```

---

## 自动化验证

```bash
# 1. 前端类型检查、38 项领域/轨迹/导出单测与双模式构建
npm run typecheck
npm test
npm run build
npm run build:server

# 2. Rust 后端 Clippy（0 警告）+ 真实 PostgreSQL 16 集成测试 + Release 构建
cargo clippy --manifest-path backend/Cargo.toml --all-targets --all-features -- -D warnings
npm run test:server
npm run build:api

# 3. Python 评测器与 Reference Agent 单测
cd eval-runner && pytest -v

# 4. Playwright 真实浏览器端到端验收（本地 18 项 / 账户 9 项 / Showcase P0-P1 8 项）
python tests/e2e.py --url http://127.0.0.1:5173/
# 启动 node --import tsx tests/browser-server.ts 后：
python tests/accounts_e2e.py
python tests/showcase_p0_p1_e2e.py
```

---

## 目录结构与关键文档

```text
game-dev-eval/
├─ backend/              # Rust 生产后端（Axum + SQLx + Argon2id）与 PostgreSQL 集成测试
├─ src/                  # React 19 前端与对比/轨迹/导出模块化组件
├─ shared/               # 共享领域模型、轨迹指标、数据清洗导出与 Showcase 种子
├─ eval-runner/          # Python 自动化评测 CLI、日志适配器与语义布点 Reference Agent
├─ public/showcase/      # 轻量化 Showcase 视觉证据缩略图
├─ deploy/               # 数据库角色初始化、配置生成与备份恢复校验脚本
├─ scripts/              # HTML 教程生成器、Rust PostgreSQL 测试入口、交互凭据输入
├─ tests/                # Vitest 领域测试与 Playwright 浏览器端到端套件
├─ docs/                 # 图文使用教学 HTML、架构说明、OpenAPI 契约、部署手册与规划文档
├─ Dockerfile            # 多阶段构建（Node + Rust -> 最小 Debian 运行镜像）
├─ compose.yaml          # App + PostgreSQL 16 容器编排
└─ compose.traefik.yaml  # Traefik HTTPS 生产反向代理覆盖配置
```

> [!NOTE]
> 核心文档索引：
> - [GameEval Studio 2.0 图文使用教学指南（HTML）](docs/GameEvalStudio_使用教学指南.html)
> - [分层架构与替换说明](docs/ARCHITECTURE.md) · [Rust 后端迁移说明](backend/PORTING.md) · [容器部署指南](docs/SERVER-DEPLOYMENT.md) · [OpenAPI 契约](docs/API.openapi.json)
> - [eval-runner CLI 说明](eval-runner/README.md) · [P0–P1 执行计划表](docs/planning/GameEvalStudio_P0_P1执行计划表.md)
> - 配套 Unity 示例工程仓库：[luty4ng/game-dev-eval-unity-examples](https://github.com/luty4ng/game-dev-eval-unity-examples)
