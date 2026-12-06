# game-eval-runner

GameEval Studio 配套 Python 自动化评测器、Agent 轨迹适配器、后训练数据清洗导出器与 Unity 语义布点 Reference Agent。

## 常用命令

```bash
# 1. 校验冻结评测包 SHA-256 完整性
python -m runner.cli validate-pkg frozen-package.zip

# 2. 执行 3 级 Verifier（编译探针 + VLM 视觉 + LLM 代码）产出可导入 Studio 的 eval-run.json
python -m runner.cli grade --pkg frozen-package.zip --submission ./Assets/Sol --model-id gpt-5.6-sol --out eval-run.json --mock

# 3. 转换 OpenAI / Claude Code / Codex 日志为标准 trajectory.jsonl
python -m runner.cli adapt-trajectory --format openai --in chat.json --out trajectory.jsonl
python -m runner.cli adapt-trajectory --format claude --in session.jsonl --out trajectory.jsonl

# 4. 从工作区备份 JSON 导出清洗后的 DPO / SFT / RLVR 数据集
python -m runner.cli export-dataset --in workspace-backup.json --format dpo --out dpo.jsonl

# 5. 运行 Unity 语义布点 Reference Agent（演示规划 + Working Memory + 防穿模自修复闭环）
python -m runner.cli run-ref-agent --out-dir ./out/semantic-agent
```

## 运行测试

```bash
pytest
```
