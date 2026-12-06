# GameEval Studio P0–P1 完整执行计划表

> **目标**：在不推翻现有分层架构的前提下，将 `GameEval Studio` 从「评测题库编辑器」升级为 **「Game Agent 自动化评测、轨迹归因与后训练数据闭环平台」**，并上线可公开演示的 Showcase 版本，同时高杠杆命中 JD-A（大模型评测/后训练数据）与 JD-B（游戏 AI 平台/Agent 工程闭环）。
>
> **总周期估算**：约 **16–20 个有效工作日（3–4 周）**，按 6 个里程碑（M1–M6）推进，每个里程碑均可独立验收、随时停表交付。

---

## 一、里程碑总览与依赖关系

### 1.1 全局里程碑排期表

| 里程碑 | 优先级 | 主题 | 建议工期 | 前置依赖 | 核心可演示产出 | 对应 JD 命中点 |
| :--- | :---: | :--- | :---: | :---: | :--- | :--- |
| **M1** | **P0** | 数据模型升级 + 多模型对比 + Failure Mode 归因 | 3 天 | 无 | 平台支持多 Run 横向对比与失败归因；现有 `Luna/Terra/Sol` 真实报告数据入库展示 | JD-A：模型对比、实验分析、失败模式<br>JD-B：评测看板产品化 |
| **M2** | **P0** | Agent Trajectory 协议与可视化回放器 | 3 天 | M1 | 标准 `trajectory.jsonl` 导入、时间线回放、4 项过程指标、Step 级失败锚定 | JD-A：多轮 Trajectory、Tool Use 评测<br>JD-B：规划/工具调用/多轮交互 |
| **M3** | **P0** | Python 自动化评测器 `game-eval-runner` + 人机校准 | 4–5 天 | M1（与 M2 可并行） | 独立 Python CLI（编译执行 + VLM 截屏 + LLM Judge）+ 平台导入与人机一致率统计 | JD-A：Python 工程、多维自动评测、Judge 校准<br>JD-B：真实引擎验证闭环 |
| **M4** | **P0** | 公开只读 Showcase 模式 + 服务器上线 | 1.5–2 天 | M1 + M2（M3 完成后可二次刷新数据） | 免登录公开演示链接（`/demo`），面试官 3 秒可看对比矩阵/轨迹/截图证据 | JD-B 加分项：可公开访问演示的 AI 工具作品 |
| **M5** | **P1** | 评测驱动后训练：SFT / DPO / GRPO(RLVR) 清洗导出 | 2.5–3 天 | M1 + M2 | 平台内数据过滤漏斗 + 样本预览 + 一键导出标准 DPO / SFT / RLVR JSONL | JD-A：后训练数据工程、清洗过滤、RLVR<br>JD-B：后训练加分项 |
| **M6** | **P1** | 精选轻量 Unity 题库 + 语义布点 Reference Agent | 3–4 天 | M3 + M5 | Shader / UI / 性能优化 + 语义布点 4 道自动化题；1 个带规划/记忆/工具调用的轻量 Python Agent 跑出真实轨迹灌入 Showcase | JD-A：Unity 场景加分项<br>JD-B：真实引擎语义布点 Agent 闭环 |

### 1.2 执行依赖图

```mermaid
flowchart LR
    M1["M1 (P0): 多Run模型 + 对比看板 + Failure Mode"] --> M2["M2 (P0): Trajectory协议与回放器"]
    M1 --> M3["M3 (P0): Python eval-runner + 人机校准"]
    M2 --> M4["M4 (P0): 公开只读Showcase上线"]
    M3 --> M4
    M2 --> M5["M5 (P1): SFT / DPO / RLVR 数据导出"]
    M3 --> M6["M6 (P1): Unity题库 + 语义布点Agent"]
    M5 --> M6
```

---

## 二、P0 阶段详细任务分解（必做核心闭环）

### M1：数据模型升级 + 多模型对比 + Failure Mode 归因（第 1–3 天）

| 任务 ID | 任务名称 | 涉及文件 / 目录 | 具体执行内容 | 验收标准（DoD） |
| :--- | :--- | :--- | :--- | :--- |
| **T1.1** | 升级共享领域 Schema（向后兼容） | `Tools/game-eval-studio/shared/model.ts`<br>`shared/domain.ts` | 1. 定义 `FAILURE_MODES` 结构化字典（规划层/工具执行层/引擎专业层，共 10–12 个标签）。<br>2. 新增 `evalRunSchema`（含 `id, label, modelId, checkpoint, harnessVersion, source: 'human'\|'auto'\|'hybrid', reviewer, evaluatedAt, costUsd, durationSec, marks, autoMarks, failureTags, trajectory?, artifacts?`）。<br>3. 在 `projectSchema` 新增 `runs: z.array(evalRunSchema).default([])`，保留旧 `review` 或在 `parseWorkspace()` 中自动将旧 `schemaVersion: 1` 的 `review` 迁移为 `runs[0]`。 | 1. 导入旧版 v1 备份 JSON 不报错且数据无损。<br>2. `npm run typecheck` 和现有 `vitest` 全绿。 |
| **T1.2** | 对比与归因纯函数引擎 | `shared/domain.ts`<br>`tests/domain.test.ts` | 实现纯计算函数：<br>1. `runSummary(task, run)`（复用现有加权分 + 硬门槛 Gate 逻辑，并输出 7 维度分项得分）。<br>2. `compareRuns(task, runs)`（生成模型×维度对比矩阵、排名、与基线分差）。<br>3. `failureBreakdown(runs)`（按模型与总计统计失败模式频次与占比）。<br>4. `agreementMetrics(task, run)`（当同时有 `autoMarks` 与 `marks` 时，计算 Exact Match、±1 一致率、平均偏差 MAE）。 | 单元测试覆盖边界情况（空 runs、缺分项、Gate 失败覆写结论、人机分歧计算）。 |
| **T1.3** | 现有三模型真实报告数据种子化 | `shared/showcase.ts`（新建） | 把 [三模型对比报告](游戏开发大模型评测_三模型对比报告.md) 中的 `GPU Driven Terrain` 任务定义、13 条核心规则映射、以及 `Luna` / `Terra` / `Sol` 的真实分项得分、证据摘要、失败模式标签整理为一份合法的 `Project` 种子数据（并打包对应截图静态资源或相对链接）。 | 种子数据通过 `validateTask()` 0 报错，3 个 Run 的总分与原报告趋势一致。 |
| **T1.4** | 前端拆模块与多 Run 对比 UI | `src/App.tsx`<br>`src/components/RunsCompareTab.tsx`（新建） | 1. 把原 `review` Tab 升级为「运行与对比」，拆出独立组件防止 `App.tsx` 臃肿。<br>2. 支持：新增/复制/删除/导入 Run、单 Run 逐条打分 + 勾选 Failure Mode 标签、多 Run 横向对比表格（高亮最高/最低分与 Gate 失败项）、失败模式分布条形图、一键导出「多模型对比分析.md」。 | 本地 `npm run dev` 打开可流畅切换单 Run 评审与多 Run 对比视图，刷新持久化正常。 |

---

### M2：Agent Trajectory 轨迹协议与可视化回放器（第 4–6 天）

| 任务 ID | 任务名称 | 涉及文件 / 目录 | 具体执行内容 | 验收标准（DoD） |
| :--- | :--- | :--- | :--- | :--- |
| **T2.1** | 定义轨迹 Schema 与过程指标计算 | `shared/trajectory.ts`（新建）<br>`shared/model.ts` | 1. 定义 `trajectoryStepSchema`：`stepIndex, phase('plan'\|'tool'\|'observe'\|'verify'\|'final'), thought, toolName?, toolArgs?, toolOutput?, isError, errorSignature?, tokens?, durationMs?, artifactRef?`。<br>2. 实现 `analyzeTrajectory(steps)` 自动计算 5 个过程指标：<br>- `totalSteps`（总步数）<br>- `toolCallCount` & `toolSuccessRate`（工具调用成功率）<br>- `loopRate`（连续相同 `errorSignature` 或相同 `toolName+toolArgs` 占比）<br>- `selfCorrectionRate`（出现 `isError=true` 后在后续 1–3 步恢复正常的比例）<br>- `totalTokens` / `totalDurationMs` | 单元测试构造正常轨迹、死循环轨迹、自修复轨迹 3 组样本，指标断言准确。 |
| **T2.2** | 轨迹日志适配器（Python） | `Tools/game-eval-runner/adapters/`（新建） | 写 2 个轻量转换器（纯标准库即可）：<br>1. `openai_adapter.py`：将标准 OpenAI `messages`（含 `tool_calls` / `tool` 角色消息）转为 `trajectory.jsonl`。<br>2. `claude_codex_adapter.py`：兼容解析本机 Coding Agent（Claude Code / Codex / 自定义 Agent）导出的 JSONL 会话日志，自动抽取工具调用与编译报错签名。 | 任取一份真实 Agent 对话日志跑脚本，输出合法 `trajectory.jsonl` 且能被 Studio 校验通过。 |
| **T2.3** | Trajectory Inspector 回放组件 | `src/components/TrajectoryInspector.tsx`（新建） | 1. 在单 Run 详情页增加「轨迹回放」子视图：顶部展示 5 项过程指标卡片 + 筛选条（仅看报错步 / 仅看工具调用 / 仅看带截图步）。<br>2. 时间线展示每步 `Plan → Tool Call → Output`，长输出默认折叠。<br>3. **过程归因交互**：每一步提供「标记 Failure Mode」按钮，把失败原因精确绑定到 `stepIndex`（支持从归因汇总表点击跳转高亮对应步骤）。 | 上传一个 20–50 步的 `trajectory.jsonl`，页面渲染无卡顿，报错步高亮与 Step 级标签保存生效。 |

---

### M3：Python 自动化评测器 `game-eval-runner` + 人机校准（第 7–11 天）

| 任务 ID | 任务名称 | 涉及文件 / 目录 | 具体执行内容 | 验收标准（DoD） |
| :--- | :--- | :--- | :--- | :--- |
| **T3.1** | Python CLI 工程脚手架与任务包解析 | `Tools/game-eval-runner/pyproject.toml`<br>`runner/cli.py`<br>`runner/package_loader.py` | 1. 初始化独立 Python 包（`pydantic` + `httpx` + `typer` 或 `argparse`）。<br>2. 实现 `eval-runner validate-pkg <zip>`：解包 `GameEval Studio` 导出的冻结 ZIP，校验 `manifest.json` SHA-256，解析 `expert/rubric.private.json` 与 `agent/task.jsonl`。 | 对真实导出的冻结 ZIP 校验通过；篡改任一字节后报错拒绝执行。 |
| **T3.2** | Verifier 1：Unity 编译 / 运行 / 性能采集器 | `runner/verifiers/unity_exec.py` | 1. **编译检查**：调用 Unity CLI（`-batchmode -quit`）或 `dotnet build` 编译目标工程/asmdef，解析编译错误数与警告数。<br>2. **运行探针解析**：读取 Unity 运行验证脚本吐出的标准 `probe_metrics.json`（`boot_ok, console_errors, avg_fps, p99_frame_ms, draw_calls, gc_alloc_bytes, custom_assertions[]`）。<br>3. 按规则中的 `method` 自动生成确定性 0–4 建议分与结构化日志证据。 | 在 `GameDevEval` 工程上跑通一次无人工干预的编译/探针解析，产出标准 JSON 证据。 |
| **T3.3** | Verifier 2 & 3：VLM 视觉评判 + LLM 代码评判 | `runner/verifiers/vlm_judge.py`<br>`runner/verifiers/llm_judge.py` | 1. **VLM-as-a-Judge**：读取固定机位截图（PNG 转 base64）+ 规则 `0–4` 分锚点 + 评测说明，调用兼容 OpenAI Vision 协议的模型，使用 JSON Schema 约束输出 `{score, confidence, reasoning, defects}`。<br>2. **LLM-as-a-Judge**：传入 Git Diff 摘要 + 运行日志 + Trajectory 摘要 + 规则锚点进行预打分。<br>3. 支持 `--mock` 模式（离线单测/演示不花 API 费）与 API 重试/成本统计。 | 1. `pytest` 覆盖 mock 模式下的打分协议与异常处理。<br>2. 实测 1 组 `Luna/Terra/Sol` 地形截图，VLM 能识别出 Luna 的条带/亮缝问题并给出合理分差。 |
| **T3.4** | 一键运行与 Studio 人机校准闭环 | `runner/cli.py`<br>`src/components/RunsCompareTab.tsx` | 1. CLI 新增 `eval-runner grade --pkg <zip> --submission <dir> --out eval-run.json`：串联 3 类 Verifier，打包产出可直接导入平台的 `eval-run.json`（含自动分 `autoMarks`、证据摘要与压缩缩略图）。<br>2. Studio 评审页支持「导入自动评测结果」按钮，导入后并排展示 `AI 预评分（含置信度与理由）` vs `专家最终分`，提供「一键采纳全部高置信项」和逐项人工覆写，实时刷新**人机一致率**指标。 | 完整跑通 `Studio 导出 ZIP → Python CLI 评测 → 产出 eval-run.json → 导入 Studio 校准 → 显示人机一致率` 端到端闭环。 |

---

### M4：公开只读 Showcase 模式 + 服务器上线（第 12–13 天）

| 任务 ID | 任务名称 | 涉及文件 / 目录 | 具体执行内容 | 验收标准（DoD） |
| :--- | :--- | :--- | :--- | :--- |
| **T4.1** | 只读 Showcase 入口与隔离保护 | `src/App.tsx`<br>`src/CloudApp.tsx`<br>`server/transport/fastify.ts` | 1. 给 `App` 增加 `readOnly?: boolean` 属性：开启时隐藏删除/保存/账户写操作按钮，顶部显示醒目的「公开演示模式（只读）· 登录专家账号」横幅。<br>2. 在登录页新增「免登录体验公开案例（Showcase）」按钮，或直接支持 `/demo` 路径加载内置预装数据（含 `GPU Terrain` 三模型对比 + 轨迹回放 + VLM/Judge 校准演示）。<br>3. 服务端无需开放任何未鉴权写接口，私有题库和 PostgreSQL 依然完全隔离。 | 隐私窗口打开 `/demo` 无需账号即可完整浏览对比矩阵、轨迹时间线、截图证据与导出预览；控制台零 401/500 报错。 |
| **T4.2** | 容器更新部署与简历展示材料 | `deploy/`<br>`compose.yaml`<br>`Tools/game-eval-studio/README.md` | 1. 运行 `npm run build:server` 与 `npm run test` / `test:server` 验证全量通过。<br>2. 部署新版容器到现有服务器，验收桌面端与移动端访问。<br>3. 截取 3 张高信息密度演示图（对比矩阵 + 轨迹回放 + 后训练数据导出）更新到 README。 | 公网/域名链接（或演示视频+截图）可稳定访问，加载时间 < 3 秒。 |

---

## 三、P1 阶段详细任务分解（拉开差距的王牌能力）

### M5：评测驱动后训练：SFT / DPO / GRPO(RLVR) 清洗导出（第 14–16 天）

| 任务 ID | 任务名称 | 涉及文件 / 目录 | 具体执行内容 | 验收标准（DoD） |
| :--- | :--- | :--- | :--- | :--- |
| **T5.1** | 数据清洗、过滤与配对核心逻辑 | `shared/datasetExport.ts`（新建）<br>`Tools/game-eval-runner/export_dataset.py` | 实现三种业界标准格式生成器与清洗管线：<br>1. **DPO / Preference（`dpo.jsonl`）**：同一任务下多 Run 自动配对 `{prompt, chosen, rejected, meta}`；支持可调过滤规则（`chosen` 必须通过硬门槛 Gate、得分差 `>= Δ`、排除低置信未校准样本、按内容哈希去重）。<br>2. **SFT Trajectory（`sft_trajectory.jsonl`）**：筛选高分 Run 的多轮轨迹，自动执行清洗（折叠/剔除无效死循环报错片段、截断超长无意义 stdout），输出标准 OpenAI / ShareGPT `messages` 格式。<br>3. **GRPO / RLVR 任务规范（`rlvr_tasks.jsonl`）**：导出 `{task_id, prompt, env_spec, binary_gate_verifiers, shaped_reward_rubric}`，明确二值可验证奖励与细粒度权重。<br>4. 同步输出**清洗漏斗统计**（总样本 → 门槛过滤 → 分差/质量过滤 → 去重后最终条数）。 | 1. 导出文件每行均为合法 JSON，符合 `LLaMA-Factory` / `verl` / `TRL` 通用字段约定。<br>2. 单元测试验证脏数据过滤与去重逻辑。 |
| **T5.2** | Studio 后训练数据导出面板 | `src/components/DatasetExportPanel.tsx`（新建）<br>`src/App.tsx` | 在「版本与导出」Tab 中新增「后训练数据集导出」区块：<br>- 切换导出目标（DPO / SFT / RLVR）<br>- 实时调参（最低分阈值、DPO 最小分差、是否仅限专家校准、是否清洗死循环步骤）<br>- 展示数据清洗漏斗统计 + 前 3 条 JSONL 语法高亮预览 + 一键下载 `.jsonl` 与 `data_card.md`。 | 在 Showcase 模式中也支持在线调节过滤参数并实时看到有效训练样本数变化与 JSONL 预览。 |

---

### M6：精选轻量 Unity 题库 + 语义布点 Reference Agent（第 17–20 天）

| 任务 ID | 任务名称 | 涉及文件 / 目录 | 具体执行内容 | 验收标准（DoD） |
| :--- | :--- | :--- | :--- | :--- |
| **T6.1** | 补齐 3 道轻量 Unity 自动评测题 | `Assets/EvalBenchmarks/`（Unity 工程内）<br>`shared/showcase.ts` | 挑选 JD-A 明确点名且单次运行 < 2 分钟的小场景，每题配 1 个极简 C# 运行探针（自动输出 `probe_metrics.json` + 固定相机截屏）：<br>1. **URP Shader 题**：卡通描边/溶解效果（检查编译零错 + 3 角度截图供 VLM 评判）。<br>2. **游戏 UI 题**：响应式背包/技能栏 HUD（检查分辨率适配无越界重叠 + 模拟点击响应断言）。<br>3. **性能优化题**：故意埋入每帧 GC 与高 DrawCall 的小场景，要求优化后满足 `GC=0` 且 `DrawCall < 阈值`。 | 至少 2–3 道题完成题目冻结 + 自动化探针验证，并有至少 2 个不同模型的实跑对比数据。 |
| **T6.2** | 轻量「Unity 语义布点」Reference Agent（命中 JD-B） | `Tools/game-eval-runner/ref_agent/`（新建） | 写一个紧凑清晰的 Python Reference Agent（非黑盒框架、核心代码 ~300–500 行，方便面试逐行讲设计）：<br>1. **Task Planner**：把策划自然语言语义约束（如「集市摊位沿主路两侧、守卫在入口、物件互不穿模」）拆解为结构化布局子目标。<br>2. **Working Memory**：维护当前场景物件坐标清单、已触发的空间碰撞/违规历史（避免重复犯错）。<br>3. **Tool Use**：调用 Unity CLI / MCP 工具执行放置、旋转、查询包围盒、固定视角截屏。<br>4. **Verify & Self-Correction Loop**：调用确定性防穿模/距离校验脚本 + VLM 视觉检查，不通过则带反馈进入下一轮修正，最多 N 轮。<br>5. 全程自动记录标准 `trajectory.jsonl` 并送入 `GameEval Studio` 展示。 | 完整跑通 1 次真实多轮迭代（最好保留「第 1 轮出现穿模/语义偏差 → 记忆记录 → 第 2–3 轮自修复通过」的真实轨迹），作为 Showcase 里的核心展示案例！ |

---

## 四、执行纪律与防踩坑清单（Scope Guardrails）

| 常见坑点 | 具体表现 | 本计划的硬性约束（防范围蔓延） |
| :--- | :--- | :--- |
| **1. UI 过度设计** | 花 3 天调图表动画、引入重型组件库或重写 CSS | 沿用现有轻量 CSS 与 Lucide 图标；对比矩阵用清晰表格 + 极简 CSS 进度条/色块即可，信息密度优先于花哨动效 |
| **2. 后端大改拆表** | 为支持 `runs[]` 去大改 PostgreSQL 表结构与认证层 | 复用现有 `Workspace` JSONB 整包原子保存机制（`docs/ARCHITECTURE.md` 已明确说明），仅在 `shared/model.ts` 扩展 Schema，零数据库迁移风险 |
| **3. 试图兼容所有引擎/所有模型框架** | 同时做 Unity + UE + Godot 执行器，或接入 5 个评测框架 | 执行器只做 **Unity** 一个引擎深打穿；轨迹只做通用 `trajectory.jsonl` + 2 个常用适配器 |
| **4. 截图塞爆 10 MB Workspace 限制** | 把高清原图 base64 直接塞进 `workspace.json` 导致服务端报 `413` | 截图原图放文件目录/静态路径，导入 `eval-run.json` 时只存相对 URL 或压缩后的小缩略图（单张 < 40 KB），并设总数上限 |
| **5. 语义布点 Agent 做成全能内容平台** | 开始加动画生成、NPC 对话、复杂寻路、编辑器插件 UI | 严格限定在「白模场景语义布点 + 空间约束校验 + 截屏自检」单一闭环，证明你的 Agent 规划/记忆/工具调用/评测闭环能力即停手 |

---

## 五、每个阶段的验证命令清单

开发过程中每完成一个里程碑，统一运行以下检查确保零回归：

```powershell
# 1. GameEval Studio 前端 + 共享领域 + 服务端测试
cd "D:\Luty\Unity Projects\GameDevEval\Tools\game-eval-studio"
npm run typecheck
npm run test
npm run build
npm run build:server

# 2. Python eval-runner 测试（M3 开始）
cd "D:\Luty\Unity Projects\GameDevEval\Tools\game-eval-runner"
pytest
```
