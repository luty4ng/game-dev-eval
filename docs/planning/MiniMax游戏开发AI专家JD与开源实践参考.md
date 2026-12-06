# MiniMax 游戏开发 AI 专家 JD 梳理与开源实践参考

## 一、岗位定性（一句话结论）

这是 **MiniMax 的「游戏开发领域 AI 专家 / 模型评测与数据专家」岗**（偏向大模型 Post-training、Eval 与 Agent Harness 方向），**不是传统游戏公司的研发岗**。核心工作是用资深游戏开发 / TA 的专业判断与工程经验，去**搭建评测体系、探索「模型 + Harness」做游戏的上限、分析 Bad Case 并反哺自研模型训练数据**。

---

## 二、JD 核心内容拆解

### 1. 四大核心职责

| 模块 | JD 原意 | 实际工作解读 |
| :--- | :--- | :--- |
| **1. 模型评测（Eval）** | 构建评测体系，系统性评估模型在各类游戏开发任务上的表现 | 设计游戏开发 Benchmark 和打分维度，量化衡量模型在代码、渲染、玩法、引擎集成等任务上的好坏。 |
| **2. 能力边界探索（Harness）** | 基于「模型 + harness + 专家经验」探索最大化发挥模型能力的办法，不断拓展人+模型在游戏开发领域的极限边界 | 搭建 AI 游戏开发工作流 / Agent 工具链（Prompt、工具调用、引擎联动、自动化验证闭环等），摸索“人 + 模型”能做出什么水平的 Demo。 |
| **3. 模型改进与数据管线** | 分析自研模型在不同游戏开发任务中的不足，沉淀结构化改进建议，构建游戏训练数据管线 | 做 Bad Case 归因，向算法团队输出结构化反馈，并将专家经验转化为可规模化的 SFT / DPO / RL 训练数据。 |
| **4. 标注管理（Data Ops）** | 参与游戏开发的评测、训练数据标注标准制定与日常标注任务、标注人员管理 | 制定标注规范、做质检、带外包或专职标注团队，保障评测集与训练集的高质量产出。 |

### 2. 任职要求分层

- **硬性门槛**
  - 本科及以上，计算机相关专业优先。
  - **3 年以上**游戏或类似应用开发经验，至少**全流程完整参与过 1 个商业级项目**，熟悉开发、TA、策划、测试的工作流。
  - 扎实的编程能力，掌握游戏开发常用数据结构与算法，**熟悉着色器编程（HLSL/GLSL）**。
- **引擎与知识面（看重“广度 + 诊断能力”）**
  - 至少熟悉一种主流游戏引擎，**UE5 优先**（Nanite、Lumen、Virtual Shadow Maps 等），熟悉问题排查、性能优化、效果提升手段。
  - 丰富的游戏开发理论与实践：实时渲染管线、物理系统（刚体动力学、布料模拟、载具物理、流体模拟）、动画系统（骨骼动画、材质动画、程序化动画）、特效系统（VFX）、网络系统、Gameplay 等。
  - *注：核心要求是全链路都懂，能准确判断 AI 生成结果的缺陷并给出专业修正方案。*
- **隐性高分项**
  - **对 AI 有兴趣和相关实践**：具备用 LLM / Coding Agent / 工具链（Harness）做游戏开发、自动化评测或数据管线的实战经历。

### 3. 岗位机会与潜在风险

- **核心亮点**：头部大模型厂一手业务，切入 Coding Agent / 游戏生成前沿赛道，积累稀缺的「游戏专家 + 模型评测 / Harness / 后训练数据」复合能力。
- **潜在风险点**：第 4 条职责明确包含日常标注任务与标注人员管理，需确认工程探索与运营管理的时间占比，避免沦为纯标注 PM。

### 4. 沟通 / 面试建议重点确认的问题

1. **精力占比**：做「Harness 探索 / 写工具」与「做评测 / 管标注团队」的时间占比大概是多少？
2. **技术栈与方向**：目前自研模型在游戏开发上主攻什么形态（UE5 / Unity 工程生成、Web / 小游戏、3D / 渲染管线还是通用 Coding Agent）？以 Unity 为主背景时的匹配度如何？
3. **团队定位**：岗位归属算法后训练 / 数据团队，还是独立 AI 应用 / 产品团队？
4. **考核指标（KPI）**：绩效更看重模型在 Benchmark 上的提分、数据产出量，还是端到端 AI 游戏 Demo 的落地效果？

---

## 三、四大职责对应的 GitHub 开源库梳理（按 Star 数与活跃度）

> 说明：以下按四大职责分组，组内**按 GitHub Star 数从高到低排序**（Star 数为 2026 年近期近似值）。

### 推荐优先上手的最小闭环组合

- **评测（Eval）**：`promptfoo`（工程快跑）+ `inspect_ai`（Agent 任务评测）
- **能力探索（Harness）**：`OpenHands` / `Cline` + `unity-mcp` / `mcp-for-blender`（打通游戏引擎与 DCC 工具）
- **数据管线与改进**：`distilabel`（合成与清洗数据）+ `LLaMA-Factory` / `verl`（理解 SFT 与 RL 后训练数据格式）
- **标注与 Bad Case 管理**：`Langfuse`（Trace + Bad Case 收集 + 人工评审队列）+ `Label Studio`（多模态 / 画面审美与规范化标注）

---

### 1. 模型评测（Eval）

| 开源库 | 近似 Star | 活跃度 | 定位与游戏开发实践切入点 |
| :--- | :--- | :--- | :--- |
| [promptfoo/promptfoo](https://github.com/promptfoo/promptfoo) | ~27.5k | 极高 | 工程化 LLM/Agent 评测与回归测试框架。适合快速搭建**游戏脚本 / Shader / 配置生成**的自动化对比评测集（支持 LLM-as-a-Judge + 自定义编译/运行断言）。 |
| [confident-ai/deepeval](https://github.com/confident-ai/deepeval) | ~14.5k | 极高 | 类似 `pytest` 的 LLM/Agent 单元测试库，内置轨迹（Trajectory）和工具调用评估。适合测 **Agent 调用引擎工具链的步骤准确率**。 |
| [EleutherAI/lm-evaluation-harness](https://github.com/EleutherAI/lm-evaluation-harness) | ~14.5k | 高 | 学术与基础模型评测的事实标准。适合了解底层模型评测框架设计，编写自定义 Benchmark Task。 |
| [open-compass/opencompass](https://github.com/open-compass/opencompass) | ~7.6k | 高 | 上海 AI Lab 出品，**国内大模型厂非常熟悉**的评测体系。适合参考其多模态、代码和长上下文评测组织方式。 |
| [UKGovernmentBEIS/inspect_ai](https://github.com/UKGovernmentBEIS/inspect_ai) | ~3.3k | 极高 | 头部大模型厂做 Agentic Eval 的核心参考框架，原生支持 Docker 沙箱、多轮工具调用与打分器，非常适合做“给模型一个游戏工程去修 Bug / 做玩法”的端到端评测。 |

---

### 2. 能力边界探索（Harness）

包含 **通用 Coding Agent Harness**（核心循环、上下文管理、沙箱）与 **游戏引擎 / DCC 专用 MCP 桥接**。

| 开源库 | 近似 Star | 活跃度 | 定位与游戏开发实践切入点 |
| :--- | :--- | :--- | :--- |
| [OpenHands/OpenHands](https://github.com/OpenHands/OpenHands) | ~94k | 极高 | 开源自治软件工程 Agent 标杆（原 OpenDevin）。适合研究完整 Agent Harness 架构（事件流、沙箱、工具编排、多 Agent 协作）及批量跑评测。 |
| [cline/cline](https://github.com/cline/cline) | ~72k | 极高 | IDE 内的自主 Coding Agent。适合直接结合 Unity / UE 工程，实践 **Rules / Skills / MCP** 组合，验证“人 + 模型”协同上限。 |
| [Aider-AI/aider](https://github.com/Aider-AI/aider) | ~50k | 高 | 终端级代码 Agent，Repo-Map（基于 tree-sitter 的代码库索引）和 Diff 编辑机制非常经典，适合学习**大型游戏代码库的上下文压缩与精准修改**。 |
| [ahujasid/mcp-for-blender](https://github.com/ahujasid/mcp-for-blender) | ~35k | 高 | Blender 的 MCP 桥接库（原 `blender-mcp`）。适合实践 AI 直接操控 3D 资产建模、材质、场景搭建的 Harness。 |
| [SWE-agent/SWE-agent](https://github.com/SWE-agent/SWE-agent) | ~21k | 高 | 普林斯顿出品，聚焦 **ACI（Agent-Computer Interface）** 设计。极度贴合 JD 的“探索模型 + harness 极限”，适合研究如何设计专门给模型用的引擎 CLI / 工具接口。 |
| [CoplayDev/unity-mcp](https://github.com/CoplayDev/unity-mcp) | ~16k | 极高 | Unity 编辑器 MCP 桥接代表项目（UE 生态也有 `unreal-mcp` 等社区库）。适合搭建**让模型进引擎创建场景、挂脚本、跑 PlayMode 验证**的闭环。 |

---

### 3. 模型改进与数据管线（Post-training & Data Pipeline）

核心目标是**将游戏开发 Bad Case 转化为高质量训练数据（SFT / 偏好对 / RL 可验证任务）**。

| 开源库 | 近似 Star | 活跃度 | 定位与游戏开发实践切入点 |
| :--- | :--- | :--- | :--- |
| [hiyouga/LlamaFactory](https://github.com/hiyouga/LlamaFactory) | ~75k | 极高 | 国内最主流的大模型微调框架（支持 SFT / DPO / PPO / 多模态）。适合实际跑通小模型微调，验证自建游戏数据对模型能力的提升效果。 |
| [verl-project/verl](https://github.com/verl-project/verl) | ~24k | 极高 | 字节开源的 RLHF / GRPO 后训练框架，各大厂做 **Agentic RL / 可验证奖励（RLVR）** 的热门基座。适合理解“如何把游戏编译通过率、帧率、单元测试封装成 Reward”。 |
| [huggingface/trl](https://github.com/huggingface/trl) | ~19.5k | 极高 | Hugging Face 官方后训练库（SFT / DPO / GRPO），生态标准，代码简洁易读。 |
| [argilla-io/distilabel](https://github.com/argilla-io/distilabel) | ~3.4k | 中高 | 专为大模型设计的**合成数据与 AI 反馈管线框架**。适合实践“用强模型 + 引擎校验器批量生成游戏代码 / Shader 训练数据并过滤”。 |
| [huggingface/datatrove](https://github.com/huggingface/datatrove) | ~3.4k | 高 | 大规模文本 / 代码数据清洗、去重、质量过滤管线（FineWeb 同款），适合学习工程化数据清洗管线设计。 |
| [NVIDIA-NeMo/Curator](https://github.com/NVIDIA-NeMo/Curator) | ~1.9k | 高 | 英伟达出品的多模态与文本数据策展管线，偏重工业级数据过滤与合成。 |

---

### 4. 标注管理（Data Ops & Annotation）

| 开源库 | 近似 Star | 活跃度 | 定位与游戏开发实践切入点 |
| :--- | :--- | :--- | :--- |
| [langfuse/langfuse](https://github.com/langfuse/langfuse) | ~38k | 极高 | 开源 LLM 工程与可观测平台，自带 **Trace 回放、人工标注队列（Annotation Queues）、Dataset 沉淀、Eval 对比**。非常贴合 AI Agent 团队日常做 Bad Case 复盘与标注流转。 |
| [HumanSignal/label-studio](https://github.com/HumanSignal/label-studio) | ~29k | 极高 | 开源多模态标注霸主，支持文本、代码、图像、视频、3D / 渲染画面对比打分及 RLHF 偏好排序，带团队任务分发与审核流。最适合实践“审美 + 专业标注标准落地”。 |
| [doccano/doccano](https://github.com/doccano/doccano) | ~10.8k | 低（近乎停更） | 经典老牌文本标注工具。Star 高但**不建议作为主力**，对多模态和现代 LLM / Agent 轨迹标注支持弱。 |
| [argilla-io/argilla](https://github.com/argilla-io/argilla) | ~5.2k | 中高 | 专为 LLM 人类反馈（RLHF / SFT / 偏好标注）和数据质量管理设计，与 `distilabel` 和 Hugging Face 生态无缝打通，适合做**标注员一致性（IAA）统计和高质量指令集筛选**。 |

---

## 四、个人最小实践闭环路线

1. **搭一个游戏开发 Harness**：用 `Cline` 或 `OpenHands` 接 `unity-mcp` / `mcp-for-blender`，设计 10~20 个典型游戏开发任务（如 HLSL Shader、GPU 驱动地形、玩法数值切片、性能排查）。
2. **建一套自动化 Eval**：用 `inspect_ai` 或 `promptfoo` 将上述任务做成可复现 Benchmark，把**编译通过、运行无报错、截图视觉审查（VLM Judge）**串成自动打分。
3. **跑通 Bad Case → 标注 → 数据管线**：把 Agent 失败轨迹导入 `Langfuse` 或 `Label Studio`，沉淀结构化缺陷分类标准（如 API 幻觉、渲染管线理解错误、空间坐标错乱），再用 `distilabel` 产出修正后的高质量 SFT / DPO 样例集。
