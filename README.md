# game-dev-eval

[![Unity](https://img.shields.io/badge/Unity-6000.5.5f1%20URP-17334c)](#unity-评测工程与轻量化探针)
[![Rust](https://img.shields.io/badge/Backend-Rust%20Axum%20%2B%20SQLx-087d88)](#gameeval-studio-20rust--react)
[![React](https://img.shields.io/badge/Frontend-React%2019%20%2B%20Vite%208-254866)](#gameeval-studio-20rust--react)
[![Python](https://img.shields.io/badge/Runner-Python%203.11%2B-3572A5)](#python-自动化评测器与-reference-agent)

面向游戏开发 Coding Agent 的**端到端自动化评测、轨迹归因与后训练数据闭环平台**，集成 Unity 6 图形/玩法/性能评测工程、Rust + React 生产级评测工作台 **GameEval Studio 2.0** 以及 Python 自动化评测器 **game-eval-runner**。

> [!TIP]
> 灰度测试用户与评测专家可直接打开离线图文手册：[GameEval Studio 2.0 使用教学指南（HTML）](Tools/game-eval-studio/docs/GameEvalStudio_使用教学指南.html)，或访问 `/demo` 免登录体验预装真实数据的公开只读 Showcase。

---

## 核心闭环架构

```mermaid
flowchart LR
  Author["1. GameEval Studio\n出题 · 质检 · 冻结 ZIP"] -->|agent/ 与 expert/ 隔离| Runner["2. Python game-eval-runner\n编译探针 · VLM · LLM Judge"]
  Runner -->|eval-run.json + trajectory.jsonl| Analyze["3. 多模型对比与轨迹回放\n人机一致率 · Step 级 Failure Mode"]
  Analyze -->|过滤 · 清洗 · 去重| Export["4. 后训练数据导出\nDPO · SFT · GRPO(RLVR)"]
  Engine["Unity 6000.5.5f1\nGPU Terrain & EvalBenchmarks"] <-->|probe_metrics.json + 固定机位截图| Runner
```

| 子系统 | 技术栈 | 核心能力 |
| --- | --- | --- |
| **GameEval Studio** (`Tools/game-eval-studio`) | **Rust**（Tokio + Axum 0.8 + SQLx 0.8 + Argon2id/scrypt）+ **PostgreSQL 16** + **React 19 / Vite 8** | 6 类任务模板与质量闸门、冻结快照与公开/私有隔离 ZIP、多模型横向对比矩阵、12 类 Failure Mode 归因、Agent 轨迹回放、AI 预评人机校准、SFT/DPO/RLVR 清洗导出、`/demo` 只读 Showcase |
| **game-eval-runner** (`Tools/game-eval-runner`) | **Python 3.11+**（零重型外部依赖） | 冻结 ZIP SHA-256 防篡改校验、Unity CLI/`dotnet` 编译与 `probe_metrics.json` 确定性评判、VLM 视觉评判、LLM 代码评判（支持 `--mock` 离线模式）、OpenAI/Claude/Codex 日志转换、Unity 语义布点 Reference Agent |
| **Unity 评测工程** (`Assets/`) | **Unity 6** (`6000.5.5f1`) + **URP 17.5.0** + **Input System** | `Luna` / `Terra` / `Sol` 三套 GPU Driven Procedural Terrain 独立程序集实现，以及 `EvalBenchmarks` 轻量化自动化探针（URP 溶解 Shader、响应式 HUD、500 实体 GC=0/DrawCall、场景语义防穿模） |

---

## 界面与评测预览

### GameEval Studio 2.0 工作台

| 多模型对比、失败归因与视觉证据 | Agent 轨迹回放与 Step 级排错 | SFT / DPO / RLVR 清洗导出漏斗 |
| --- | --- | --- |
| ![多模型对比看板](Tools/game-eval-studio/docs/screenshots/tutorial-compare.png) | ![轨迹回放器](Tools/game-eval-studio/docs/screenshots/tutorial-trajectory.png) | ![后训练数据导出](Tools/game-eval-studio/docs/screenshots/tutorial-dataset-export.png) |

### Unity GPU Driven Terrain 三模型实测对比

三套实现使用同一份 GPU 驱动地形提示词在独立 `asmdef` 中完成（Compute Shader FBM 高度场 → GPU 顶点生成 → 差分法线 → 程序化着色，无外部贴图）：

| 排名 | 工作区 | 渲染方案 | LOD / 覆盖范围 | 证据加权分 | 结论摘要 |
| ---: | --- | --- | --- | ---: | --- |
| 1 | **Sol** | `Graphics.RenderPrimitives` + patch/skirt clipmap | 7 级，1–64m，4096×4096m | **94.8 / 100** | dirty LOD 增量 Dispatch、贴地误差 0、组件级 GC=0 与 1km Autopilot 探针闭环最完整 |
| 2 | **Terra** | `Graphics.DrawProcedural` + GPU height buffer | 6 级，1–32m，4096×4096m | **81.8 / 100** | 架构清晰、视觉稳定，但每帧全量 Dispatch 且交互/GC 运行态闭环不足 |
| 3 | **Luna** | 静态 Mesh + 6 个 `MeshRenderer` ring | 6 级，1–32m，4096×4096m | **75.0 / 100** | 组件式路径成立，但正常/远景存在环带亮缝风险且缺少系统级 GC=0 证明 |

| Luna | Terra | Sol |
| --- | --- | --- |
| ![Luna 正常视图](Assets/Luna/Report/Luna_GpuTerrain_Normal_Verified2.png) | ![Terra 正常视图](Assets/Terra/Report/Terra_Normal.png) | ![Sol 正常视图](Assets/Sol/Report/Sol_Normal_View.png) |

完整 16 维度权重、扣分原因与原始证据见 [三模型对比报告](Docs/游戏开发大模型评测_三模型对比报告.md)。

---

## 快速开始

### 1. GameEval Studio 2.0（Rust + React）

#### 本地单机模式（无需 PostgreSQL）

需要 Node.js `22.12+`：

```bash
cd Tools/game-eval-studio
npm ci --registry=https://registry.npmjs.org
npm run dev
```

打开 `http://127.0.0.1:5173/` 使用本地工作区，或直接访问 `http://127.0.0.1:5173/demo` 免登录浏览预装真实案例。

#### 生产容器模式（Rust 单二进制 + PostgreSQL 16）

生产镜像通过多阶段构建（Node 构建前端 + Rust 编译后端 → 最小 `debian:bookworm-slim` 运行镜像，**容器内不含 Node.js**），内置 `healthcheck` 与运维子命令：

```bash
cd Tools/game-eval-studio
# 1. 参考 .env.example 生成独立密钥的 .env（或使用 deploy/configure.py）
# 2. 构建并启动数据库与初始化迁移
docker compose -f compose.yaml -f compose.traefik.yaml build app
docker compose -f compose.yaml -f compose.traefik.yaml up -d db
docker compose -f compose.yaml -f compose.traefik.yaml run --rm -T app migrate
python3 scripts/account-input.py admin | docker compose -f compose.yaml -f compose.traefik.yaml run --rm -T app admin
docker compose -f compose.yaml -f compose.traefik.yaml up -d app
```

> [!IMPORTANT]
> 从旧版 Node.js + Better Auth 升级到 Rust 后端无需清空数据库或重置密码：Rust 后端保持 100% 兼容的表结构，可校验旧版 `scrypt` 哈希并在用户首次登录成功后透明升级为 Argon2id。详细对照见 [Rust 后端迁移说明](Tools/game-eval-studio/backend/PORTING.md)。

---

### 2. Python 自动化评测器与 Reference Agent

需要 Python `3.11+`：

```bash
cd Tools/game-eval-runner

# 1. 校验冻结评测包 SHA-256（篡改任意字节将拒绝执行）
python -m runner.cli validate-pkg path/to/frozen-package.zip

# 2. 执行 3 级 Verifier（编译探针 + VLM 视觉 + LLM 代码）并输出可导入 Studio 的 eval-run.json
python -m runner.cli grade --pkg path/to/frozen-package.zip --submission ../../Assets/Sol --model-id gpt-5.6-sol --out eval-run.json --mock

# 3. 转换 OpenAI / Claude Code / Codex 日志为标准 trajectory.jsonl
python -m runner.cli adapt-trajectory --format claude --in session.jsonl --out trajectory.jsonl

# 4. 运行 Unity 语义布点 Reference Agent（演示规划 -> 碰撞检测 -> Working Memory -> 自修复闭环）
python -m runner.cli run-ref-agent --out-dir ./out/semantic-agent

# 5. 从工作区备份批量导出清洗后的 DPO / SFT / RLVR 数据集
python -m runner.cli export-dataset --in workspace-backup.json --format dpo --min-score 75 --min-gap 8 --out dpo.jsonl
```

---

### 3. Unity 评测工程与轻量化探针

1. 使用 Unity `6000.5.5f1` 打开仓库根目录。
2. 打开以下任一 GPU 地形场景并点击 **Play**（推荐优先查看证据最完整的 `Sol.unity`）：
   - `Assets/Sol/Sol.unity`
   - `Assets/Terra/Terra.unity`
   - `Assets/Luna/Luna.unity`
3. 轻量化自动化探针位于 `Assets/EvalBenchmarks/`（独立程序集 `GameDevEval.Benchmarks`），包含 URP 卡通溶解 Shader、响应式 HUD、500 实体 GC=0/DrawCall 与空间语义防穿模验证脚本，统一输出 `probe_metrics.json`。

<details>
<summary>GPU 地形场景运行控制键位与 Autopilot 路径</summary>

| 按键 / 操作 | 功能 |
| --- | --- |
| 鼠标左键 / `Esc` | 锁定或释放鼠标视角 |
| `W / A / S / D` + `Shift` | 沿水平视线移动（默认 `8 m/s`，按住 Shift 加速至 `40 m/s`） |
| `F1` | 循环切换正常视图、LOD 分级视图、线框视图 |
| `P` | 开关 `25 m/s` Autopilot（路径 `(0,0) → (500,0) → (500,500) → (-500,500) → (-500,-500) → (0,0)`，高度保持地形 + `1.7m`） |

</details>

---

## 自动化验证

仓库各层均配有可独立执行的自动化测试与构建验证：

```bash
# 1. 前端类型检查、38 项共享领域/轨迹/数据集导出单测与双模式构建
cd Tools/game-eval-studio
npm run typecheck
npm test
npm run build
npm run build:server

# 2. Rust 后端 Clippy（0 警告）+ 真实 PostgreSQL 16 全量集成测试 + Release 构建
cargo clippy --manifest-path backend/Cargo.toml --all-targets --all-features -- -D warnings
npm run test:server
npm run build:api

# 3. Python 评测器与 Reference Agent 测试
cd ../game-eval-runner
pytest -v

# 4. Playwright 真实浏览器端到端验收（本地 18 项 / 账户 9 项 / Showcase P0-P1 8 项）
cd ../game-eval-studio
python tests/e2e.py --url http://127.0.0.1:5173/
# 启动 node --import tsx tests/browser-server.ts 后：
python tests/accounts_e2e.py
python tests/showcase_p0_p1_e2e.py
```

---

## 目录结构与关键文档

```text
game-dev-eval/
├─ Assets/
│  ├─ Luna/ · Terra/ · Sol/         # 三套独立 asmdef 的 GPU Driven Terrain 实现与 Report 证据
│  ├─ EvalBenchmarks/               # 轻量化 Unity 自动化探针（Shader / UI / Perf / SemanticLayout）
│  └─ _Settings/                    # URP 17.5 项目渲染设置
├─ Tools/
│  ├─ game-eval-studio/             # 评测与后训练数据工作台（React 19 + Rust Axum/SQLx + Docker）
│  │  ├─ backend/                   # Rust 后端源码、单元测试与 PostgreSQL 集成测试
│  │  ├─ shared/                    # 共享领域模型、轨迹指标、数据清洗导出与 Showcase 种子
│  │  ├─ src/                       # React 前端页面与对比/轨迹/导出模块化组件
│  │  └─ docs/                      # 图文使用教学 HTML、架构说明、OpenAPI 契约与部署手册
│  └─ game-eval-runner/             # Python 自动化评测 CLI、日志适配器与语义布点 Reference Agent
└─ Docs/                            # 统一任务提示词、三模型对比报告与 P0–P1 演进计划
```

> [!NOTE]
> 核心文档索引：
> - [GameEval Studio 2.0 图文使用教学指南（HTML）](Tools/game-eval-studio/docs/GameEvalStudio_使用教学指南.html)
> - [GameEval Studio 应用说明](Tools/game-eval-studio/README.md) · [分层架构说明](Tools/game-eval-studio/docs/ARCHITECTURE.md) · [Rust 迁移说明](Tools/game-eval-studio/backend/PORTING.md) · [容器部署指南](Tools/game-eval-studio/docs/SERVER-DEPLOYMENT.md)
> - [game-eval-runner CLI 说明](Tools/game-eval-runner/README.md)
> - [三模型对比报告](Docs/游戏开发大模型评测_三模型对比报告.md) · [GPU 地形统一提示词](Docs/游戏开发大模型评测_GPU驱动地形任务提示词_下发版.md) · [P0–P1 执行计划表](Docs/GameEvalStudio_P0_P1执行计划表.md)
