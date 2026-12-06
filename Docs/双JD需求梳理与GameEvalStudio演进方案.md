# 双 JD 需求梳理与 GameEval Studio 演进切入方案

> 本文档整理自两份目标岗位 JD（**JD-A：大模型评测与后训练数据方向**、**JD-B：游戏 AI 内容生产平台与 Agent 工程方向**），结合当前仓库 [GameDevEval](../README.md) 与 [GameEval Studio](../Tools/game-eval-studio/README.md) 的实际现状，给出「做什么 / 不做什么」的务实切入策略与迭代路线。

---

## 一、两份 JD 核心要求梳理与对比

### 1. 岗位定位对比

| 维度 | JD-A：大模型评测 / 后训练数据（偏算法工程与 Eval） | JD-B：AI 内容生产平台 / Agent 工程（偏游戏研发与产品落地） | 两者的核心交集（高杠杆切入区） |
| :--- | :--- | :--- | :--- |
| **核心目标** | 用评测体系、自动化验证和高质量数据（SFT/DPO/RL/Trajectory）驱动模型迭代 | 将 Agent 能力产品化并嵌入真实游戏生产管线，打造易用工具平台 | **面向真实游戏/引擎场景的 Agent 评测闭环 + 可演示的工程化工具** |
| **Agent 关注点** | 规划、执行、Tool Use、多轮 Trajectory 数据生产、失败模式分析 | 任务规划、记忆管理、工具调用、多轮交互、评测闭环 | **多轮 Agent 轨迹（规划 / 工具调用 / 自修复）与过程评测** |
| **评测要求** | Benchmark、任务集、指标；规则 / 程序执行 / 视觉理解 / LLM-as-a-Judge | Agent 评测闭环、可验证的真实管线效果 | **自动化多维打分（编译执行 + VLM 视觉 + LLM Judge + 专家校准）** |
| **引擎/游戏背景** | 加分项：Unity 场景（Shader、粒子、UI、场景构建、性能分析） | 必选项：研发全流程与引擎原理（渲染/动画/物理），嵌入生产管线 | **基于 Unity 真实工程的端到端任务集与自动化验收** |
| **工程栈** | Python（自动化评测/数据处理/实验分析）；加分：DeepSpeed/FSDP/Megatron | Python / TypeScript / C++；独立落地完整工具产品（非简单调 API Demo） | **TS Web 平台（已有） + Python 自动化评测与数据管线（补齐）** |
| **后训练要求** | 必选项：SFT / RLHF / DPO / GRPO、数据构造/清洗/过滤/质控/配比分析 | 加分项：SFT / LoRA / RLHF / GRPO / DPO 实战经验 | **从评测结果自动生产标准 SFT / DPO / RLVR（可验证奖励）数据** |
| **典型加分项** | Code LLM / Coding Agent、大规模 Trajectory、Checkpoint 对比与能力分析 | TA（PCG/动捕/DCC）、TD（关卡/原型/UGC）、引擎 C++、**可公开演示的作品** | **公开可访问的在线演示站 + 模型/Checkpoint 横向能力对比报告** |

### 2. JD 原始要求要点拆解

#### JD-A（大模型评测与后训练方向）
- **硬性/核心能力**：
  1. **评测体系建设**：参与 Benchmark、任务集、评测指标与自动化验证流程建设。
  2. **多维评测方法**：规则、程序执行、视觉理解（VLM）、LLM-as-a-Judge 至少掌握一种以上；覆盖 Agent 规划、执行、工具使用与**失败模式分析**。
  3. **Agent 与轨迹数据**：具备 Agent / Function Calling / Tool Use / Code LLM 经验，理解多轮 **Agent Trajectory** 数据生产与自动化评测。
  4. **后训练与数据工程**：熟悉 SFT、RLHF、DPO、GRPO，理解评测如何驱动后训练；掌握 SFT 构造/清洗/过滤/质控、Preference/RL 数据设计、数据配比与实验分析。
  5. **工程与分析**：熟练使用 Python 搭建自动化评测、数据处理与实验分析工具；能从数据、训练策略、模型能力多角度定位问题。
- **加分项**：Code LLM / Coding Agent 经验；大规模 Trajectory 生产；模型能力分析与 Benchmark 构建；**熟悉 Unity（Shader / 粒子 / UI / 场景构建 / 性能分析）**；后训练团队经历（Checkpoint 分析、SFT/RL 对比、模型融合验证）。

#### JD-B（游戏 AI 内容生产平台 / Agent 工程方向）
- **核心职责与要求**：
  1. **内容生产场景**：NPC 生成与语义布点、动画生成与预览、人车流模拟、AI 辅助调整。
  2. **Agent 系统核心模块**：任务规划、记忆管理、工具调用、多轮交互与**评测闭环**。
  3. **平台产品化落地**：Python / TypeScript / C++ 至少精通一门；与策划/美术/程序协作，把 AI 原子能力产品化，**非简单 API 调用级 Demo**。
  4. **引擎与研发管线理解**：理解渲染、动画、物理等基本原理，能将 AI 嵌入真实游戏生产管线。
- **加分项**：TA（Houdini / UE PCG / 动画重定向 / 动捕 / DCC 插件）；TD（关卡/玩法/蓝图/Unity 原型/开放世界/UGC）；UE/Unity C++ 与编辑器工具链；大模型后训练实战；**可公开访问或演示的 AI Agent / 工具类作品**；熟悉主流品类关卡与玩法设计。

---

## 二、GameEval Studio 现状诊断（事实基线）

基于当前仓库代码（`shared/model.ts`、`docs/ARCHITECTURE.md`、`README.md`）的现状盘点：

| 模块 | 当前已有能力（已验证） | 当前缺口（相对两份 JD） |
| :--- | :--- | :--- |
| **题库与专家规则（Authoring）** | 6 类游戏开发模板、环境/约束定义、需求列表（`REQ`）、规则集（`RULE` + 7 维度 + 5 种方法 + 权重 + 硬门槛 `gate` + 0-4 锚点）、公开/私有分离导出 | 已很扎实，但停留在「出题与手工表」阶段，缺少与外部执行器的标准联动协议 |
| **质检与版本管理** | 覆盖度/权重/门槛静态校验、版本冻结快照、草稿 Diff、PostgreSQL 多账户 + Docker/Traefik 部署 | 缺少「公开只读 Showcase 演示模式」，外部面试官无法零门槛直接点开体验 |
| **评测执行与打分（Execution & Scoring）** | 仅支持单份提交的手工试评（`reviewSchema` 仅存单一 `submission` 和人工 `marks`） | **核心短板**：无自动化执行器（编译/运行/截屏/性能采样）、无 VLM/LLM-as-a-Judge 预评、无人机一致性校准 |
| **多模型对比与归因（Analysis）** | 仓库外层仅有手工写的《三模型对比报告.md》；平台内无多 Run 对比能力 | 缺少多模型 / 多 Checkpoint 横向对比矩阵、缺少结构化 **Failure Mode（失败模式）** 分类与统计 |
| **轨迹与后训练数据（Trajectory & Data）** | 无 | 缺少多轮 Agent Trajectory 回放与过程指标；缺少 SFT / DPO / GRPO(RLVR) 标准数据集清洗与导出 |

**诊断结论**：
1. 你现有的 `GameEval Studio` 架构分层非常干净（前端 React + TS 共享领域模型 + 后端 Fastify/PG + 容器部署），已经彻底摆脱了「玩具 Demo」的质疑。
2. 它目前最大的瓶颈在于定位停留在**「评测题库编辑器」**，还没有跨过**「自动化评测闭环 + 轨迹分析 + 后训练数据生产」**这道分水岭——而这恰恰是两份 JD 含金量最高、且最容易在现有架构上长出来的部分。

---

## 三、切入决策矩阵：好切入 vs 放弃

原则：**顺着现有平台和 Unity 背景做高杠杆延伸，一鱼两吃（同时覆盖 JD-A 与 JD-B）；重资产、重算力、跨方向的内容生成或底层引擎需求果断放弃。**

| 方向 / JD 要求 | 来源 | 切入评估 | 推荐策略 | 判断理由 |
| :--- | :--- | :--- | :--- | :--- |
| **1. 多维自动化打分闭环（编译执行 + VLM 视觉 + LLM Judge + 专家校准）** | JD-A 核心 / JD-B 评测闭环 | **极好切入（P0）** | **重点做** | `shared/model.ts` 已有 `METHODS`、`anchors` 和 `evidence` 字段，补一个 Python Runner + 平台导入与校准界面就能直接打通闭环 |
| **2. 多模型/Checkpoint 横向对比 + 失败模式（Failure Mode）归因** | JD-A 核心与加分 | **极好切入（P0）** | **重点做** | 只需把单 `review` 扩展为 `runs[]`，立刻把你已做过的 `Luna/Terra/Sol` 对比可视化沉淀进平台，并直接回答「如何定位模型问题」 |
| **3. Agent Trajectory 轨迹回放与过程评测（规划/工具调用/自修复）** | JD-A 核心 / JD-B 核心 | **极好切入（P0）** | **重点做** | 定义通用 `trajectory.jsonl` 协议接入现有 Agent（Codex/Claude/OpenHands/自写轻量脚本）日志，零成本展示对多轮工具调用与过程评测的掌控力 |
| **4. 评测驱动后训练：一键导出 SFT / DPO / GRPO(RLVR) 数据集** | JD-A 核心 / JD-B 加分 | **极好切入（P1）** | **重点做** | 平台已握有「题目 + 多模型产出/轨迹 + 锚点评分 + 失败标签」，加一层过滤/去重/配对导出器就能产出高质量训练数据，切中 JD-A 灵魂 |
| **5. 补齐 Unity 典型评测题 + 1 个轻量 Reference Agent（含语义布点/Shader）** | JD-A 加分 / JD-B 核心 | **较好切入（P1）** | **精选 3~4 题** | 覆盖 JD-A 点名的 Shader/粒子/UI/性能分析，再做 1 个对接 Unity MCP 的「语义布点 + 自检」小型 Agent，顺带给 JD-B 展示规划/记忆/工具调用闭环 |
| **6. 公开可访问的在线 Showcase 模式（免登录体验完整案例）** | JD-B 加分 / 简历亮点 | **极好切入（P0）** | **必须做** | 已有 `deploy/` 与 Traefik，加一个只读 Demo 入口放进简历，直接命中 JD-B 加分项第 5 条，极大提升面试通过率 |
| **7. 单卡小规模 LoRA SFT/DPO 闭环验证（可选）** | JD-A 核心 / JD-B 加分 | **中（P2 选做）** | **有余力再做** | 用平台导出的数据在 `LLaMA-Factory` 跑一次小模型微调，再把微调前后两个 Checkpoint 拉回平台对比，能把「评测驱动后训练」闭环讲满 |
| **分布式训练框架（DeepSpeed / FSDP / Megatron）** | JD-A 优先项 | **不好切入** | **放弃（不进平台）** | 需要多卡集群且与评测平台无关；仅需在面试前做理论与概念储备 |
| **万级并发集群 Trajectory 沙箱调度** | JD-A 加分项 | **不好切入** | **放弃** | 个人无 Windows/Unity 渲染节点集群，把单机/小批量协议与数据结构设计成可扩展即可 |
| **NPC 生成 / 动画生成重定向 / 人车流模拟 / 动捕 / Houdini / UE PCG** | JD-B 职责与 TA 加分 | **极难切入** | **放弃** | 每个都是独立大管线，硬塞会把评测平台做成四不像；最多保留 1 道「场景语义布点」评测题 |
| **UE/Unity C++ 引擎底层修改 / DCC 插件开发** | JD-B 加分项 | **投入产出低** | **放弃** | 与现有 TS/Python + Unity C# 路线割裂，短期内难以形成有说服力的深度成果 |
| **复杂外包标注派单 / 计费 / 权限审批流** | 常规平台需求 | **无差异化** | **停止投入** | 现有账户与邀请机制已够用，切忌在 CRUD 上消耗精力 |

**决策结论**：
- **最佳定位升级**：把 `GameEval Studio` 从「游戏评测出题工具」升级为 **「Game Agent 评测、轨迹归因与后训练数据闭环平台（Authoring → Automated Eval → Trajectory & Failure Analysis → SFT/DPO/RLVR Export）」**。
- 这条路线既不需要重造分布式训练或大型内容生产管线，又能用**同一个代码库**同时支撑 JD-A（80% 核心命中）与 JD-B（评测闭环 + Agent 工程 + 真实引擎落地 + 公开产品作品）。

---

## 四、具体切入点与工程落地方案（对接现有架构）

### 切入点 1：多维自动化评测器（Python `eval-runner`）+ 人机校准
- **为什么用 Python**：直接补齐 JD-A 的「熟练使用 Python 构建自动化评测、数据处理与实验分析工具」，同时与现有 TypeScript 平台解耦（通过冻结 ZIP 包与结果 JSON 通信）。
- **具体能力（3 级 Verifier）**：
  1. **规则与程序执行层（Deterministic）**：调用 Unity CLI / `dotnet build` 验证零编译错误、Shader 无变体报错；运行场景自动化验证脚本，采集启动成功与否、Console Error 数、平均 FPS / DrawCalls / 内存 JSON。
  2. **视觉理解层（VLM-as-a-Judge）**：读取固定相机机位截图（如 3~5 张多角度 PNG）+ 规则中的 `0-4` 分锚点，调用 VLM 输出 `{score, confidence, reasoning, visual_defects[]}`。
  3. **代码与轨迹评判层（LLM-as-a-Judge）**：读取 Git Diff + 运行日志 + Rubric 锚点自动预打分。
- **平台端改动（`Tools/game-eval-studio`）**：
  - 支持导入 `eval-result.json` 生成预评记录。
  - 在评审页并排展示「AI 预评分 + 证据截图/日志」与「专家最终分」，支持一键采纳或修正，并自动计算 **人机一致率（Exact Match / Within ±1 / Spearman r）**，用数据证明你的 Judge 靠谱。

### 切入点 2：多模型 / Checkpoint 对比看板 + Failure Mode 归因
- **数据结构演进（`shared/model.ts`）**：
  - 将 `project.review` 扩展为 `project.runs: EvalRun[]`，每个 `EvalRun` 记录 `modelId`、`checkpoint`、`harnessVersion`、`timestamp`、`cost`、`latency`、`marks`、`trajectorySummary`、`failureTags`。
- **界面与分析能力**：
  - **横向对比矩阵**：同一道题下对比不同模型（如你已有的 `Luna / Terra / Sol` 或不同微调 Checkpoint）在 7 个维度上的得分、硬门槛通过率、耗时与 Token 成本。
  - **结构化 Failure Mode 标签库**（预设游戏 Agent 高频错误）：
    - 规划层：`需求遗漏`、`架构拆解错误`
    - 工具与执行层：`Unity API 幻觉/版本错配`、`编译报错死循环`、`工具参数错误`、`资产/路径引用丢失`
    - 领域专业层：`Shader 语义/光照错误`、`UI 适配/事件绑定失效`、`性能超预算`、`视觉效果不符`
  - 自动汇总各模型的失败模式占比，一键生成「模型短板与数据补齐建议」Markdown 报告。

### 切入点 3：Agent Trajectory 轨迹回放与过程评测
- **标准输入协议**：定义轻量的 `trajectory.jsonl`（每行一个 Step：`step_index`、`thought/plan`、`tool_name`、`tool_args`、`tool_output`、`error_flag`、`tokens`、`duration_ms`、`artifact_ref`），写一个轻量转换脚本兼容常见 Agent 日志（Codex / Claude Code / OpenHands / 自定义 Python Agent）。
- **平台端 Trajectory Inspector**：
  - 时间线式展开每一步「思考 → 工具调用 → 引擎反馈（编译报错/截图）→ 自我修正」。
  - 自动计算 4 个高价值过程指标：**总步数、工具调用有效率、重复报错率（Loop Rate）、首错自修复率（Self-Correction Rate）**。
  - 评审员可以直接把某一条 Failure Mode 锚定到具体的 `Step #N`，实现**从结果评测下钻到过程归因**。

### 切入点 4：评测驱动后训练的数据导出器（SFT / DPO / GRPO-RLVR）
- **在平台新增「后训练数据导出（Training Data Export）」面板**：
  1. **Preference / DPO 导出（`.jsonl`）**：对同一任务的多个 `EvalRun` 自动两两配对，配置过滤条件（如 `chosen.gatePassed == true`、`score_diff >= 1.0`、`已专家校准`），输出标准 DPO 格式并附带清洗统计（总对数、过滤掉的脏样本数及原因）。
  2. **SFT Trajectory 导出（`.jsonl`）**：筛选高分 Run 的 Trajectory，自动执行**清洗规则**（剔除冗余探索/空转报错重试片段、过滤超长无意义日志），导出标准多轮 Tool-Use SFT 数据。
  3. **GRPO / RLVR 任务包导出**：导出 `{prompt, env_snapshot, verifier_script, reward_weights}`，明确区分「硬门槛二值奖励（编译/可运行）」与「细粒度连续奖励（性能/规则项/VLM 分）」。

### 切入点 5：精选 Unity 任务集 + 1 个轻量 Reference Agent + 公开 Demo 站
- **精选 4 道轻量化 Unity 任务**（不要每道都像 GPU Terrain 那么重，保证自动化跑得快）：
  1. **Shader 任务**：URP 水面/卡通描边/溶解 Shader（可自动化编译 + 固定相机截图对比）。
  2. **UI 任务**：响应式背包/技能栏 HUD（可自动化 UI 布局重叠检测 + 模拟点击事件验证）。
  3. **性能优化任务**：给定一个故意写烂的卡顿场景（GC 分配 / 过多 DrawCall），要求 Agent 诊断并优化到目标帧率与 DrawCall 阈值。
  4. **场景语义布点任务（同时切中 JD-B）**：给定室内/城镇白模场景与策划语义约束（如「商人摊位靠主路、守卫在入口两侧、彼此不穿模」），让 Agent 通过 **规划 + 记忆 + Unity CLI/MCP 工具调用** 完成布点、截图自检与修正。
- **公开可访问演示站（Showcase Mode）**：
  - 在现有 Docker 部署上开启只读 Demo 模式，预装上述 2~4 个完整任务的真实多模型评测数据、截图证据、Trajectory 回放和 DPO/SFT 导出预览。

---

## 五、分阶段执行建议（约 3~4 周轻量推进）

| 阶段 | 周期建议 | 核心交付物 | 对应 JD 证据点 |
| :--- | :--- | :--- | :--- |
| **Phase 1：数据模型升级与对比归因** | 第 1 周 | `EvalRun[]` 多模型对比矩阵 + Failure Mode 标签统计 + 把现有 `Luna/Terra/Sol` 报告数据灌入平台 + 开启公开只读 Showcase | JD-A：模型能力对比、实验分析、失败模式<br>JD-B：公开可演示的工具产品 |
| **Phase 2：Python 自动化评测与轨迹回放** | 第 2 周 | `python/eval_runner`（Unity CLI 编译/运行/截屏 + VLM/LLM Judge 预评 + 人机一致率）+ 平台 Trajectory Inspector 回放器 | JD-A：Python 工程、多维自动化评测、Trajectory<br>JD-B：多轮工具调用与评测闭环 |
| **Phase 3：后训练数据管线 + 精选 Unity 案例** | 第 3 周 | SFT / DPO / RLVR 清洗过滤导出器 + 补 2~3 个轻量 Unity 题（含 1 个 Agent 语义布点 Demo 跑通全流程） | JD-A：SFT/DPO/GRPO 数据工程、Unity 场景<br>JD-B：Agent 规划/记忆/工具调用嵌入真实引擎 |
| **Phase 4（选做）：小模型微调前后对比** | 第 4 周 | 用导出数据跑一次小规模 LoRA SFT/DPO，在平台里展示 `Base vs Finetuned` 提分曲线与失败模式下降比例 | JD-A：评测驱动后训练迭代闭环（王炸级加分） |

---

## 六、面试表达与作品包装建议

1. **投 JD-A 时重点展示**：`GameEval Studio` + `eval_runner` 如何实现「题目冻结 → 编译/运行/VLM 多维自动打分 → 人机一致性校准 → Trajectory 失败模式归因 → 自动化清洗导出 DPO/SFT/RLVR 数据」，用真实数据和 Bad Case 图表说话。
2. **投 JD-B 时重点展示**：公开在线 Demo 链接 + 「语义布点 / Unity 场景构建」的 Reference Agent（拆解你的任务规划、错误记忆、工具调用协议、引擎联动与自检评测闭环），强调它不是简单套壳调 API，而是嵌入了真实 Unity 研发管线的工程化产品。
3. **边界保持克制**：不要试图把所有加分项塞进一个项目——把**「游戏 Coding Agent 自动化评测 + 轨迹归因 + 后训练数据闭环」**这一条主线做深、做透、做出真实可点开的在线 Demo，远比堆十个半成品模块更有杀伤力。
