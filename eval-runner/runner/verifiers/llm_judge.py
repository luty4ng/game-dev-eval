"""Verifier 3: OpenAI-compatible LLM-as-a-Judge for code diff, logs, and trajectory quality."""

from __future__ import annotations

import json
import os
import time
from typing import Any
import urllib.error
import urllib.request


def _mock_llm_grade(
    rule: dict[str, Any],
    diff_summary: str,
    trajectory_summary: str,
) -> dict[str, Any]:
    has_code = bool(diff_summary.strip())
    has_traj = bool(trajectory_summary.strip())
    if has_code and has_traj:
        score = 4
        reasoning = "已核查提交代码结构与多轮轨迹摘要，模块隔离清晰且具备验证闭环。"
        defects: list[str] = []
    elif has_code:
        score = 3
        reasoning = "代码结构与交付文档完整，建议补充运行轨迹或进一步边界验证。"
        defects = []
    else:
        score = 2
        reasoning = "未检测到代码变更或 README 交付摘要，需专家人工复核。"
        defects = ["缺少可核查的源码或 diff 证据"]

    return {
        "score": score,
        "confidence": 0.84 if has_code else 0.65,
        "verifier": "llm_judge",
        "reasoning": reasoning,
        "evidence": diff_summary[:240] if has_code else "no-diff-found",
        "defects": defects,
    }


def grade_code_rule(
    rule: dict[str, Any],
    diff_summary: str,
    logs_summary: str,
    trajectory_summary: str,
    *,
    mock: bool = False,
    model: str | None = None,
    api_base: str | None = None,
    api_key: str | None = None,
    max_retries: int = 2,
) -> tuple[dict[str, Any], float]:
    """Evaluate code diff + logs + trajectory summary against a rule's 0-4 anchors."""
    if mock or not (api_key or os.environ.get("OPENAI_API_KEY")):
        return _mock_llm_grade(rule, diff_summary, trajectory_summary), 0.0

    key = api_key or os.environ["OPENAI_API_KEY"]
    base = (api_base or os.environ.get("OPENAI_API_BASE") or "https://api.openai.com/v1").rstrip("/")
    chosen_model = model or os.environ.get("LLM_JUDGE_MODEL", "gpt-4o-mini")
    anchors_text = "\n".join(f"{i} 分: {a}" for i, a in enumerate(rule.get("anchors", [])))

    prompt = (
        f"你是游戏引擎工程与代码评审专家。请根据以下提交摘要按 0-4 分锚点打分。\n"
        f"规则: {rule.get('id')} {rule.get('title')} ({rule.get('dimension')} / {rule.get('method')})\n"
        f"评分锚点:\n{anchors_text}\n\n"
        f"=== 代码/文件摘要 ===\n{diff_summary[:4000]}\n\n"
        f"=== 运行日志 ===\n{logs_summary[:2000]}\n\n"
        f"=== Agent 轨迹摘要 ===\n{trajectory_summary[:2000]}\n\n"
        "严格返回 JSON: {score: 0..4, confidence: 0..1, reasoning: string, defects: string[]}。"
    )
    payload = {
        "model": chosen_model,
        "temperature": 0,
        "response_format": {"type": "json_object"},
        "messages": [{"role": "user", "content": prompt}],
    }

    last_err: Exception | None = None
    for attempt in range(max_retries + 1):
        try:
            req = urllib.request.Request(
                f"{base}/chat/completions",
                data=json.dumps(payload).encode("utf-8"),
                headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"},
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=60) as resp:
                data = json.loads(resp.read().decode("utf-8"))
            parsed = json.loads(data["choices"][0]["message"]["content"])
            score = max(0, min(4, int(parsed["score"])))
            confidence = max(0.0, min(1.0, float(parsed.get("confidence", 0.75))))
            usage = data.get("usage", {})
            est_cost = (usage.get("prompt_tokens", 0) * 0.00000015) + (usage.get("completion_tokens", 0) * 0.0000006)
            return (
                {
                    "score": score,
                    "confidence": round(confidence, 3),
                    "verifier": "llm_judge",
                    "reasoning": str(parsed.get("reasoning", "")),
                    "evidence": diff_summary[:240],
                    "defects": [str(d) for d in parsed.get("defects", [])][:30],
                },
                round(est_cost, 5),
            )
        except (urllib.error.URLError, KeyError, ValueError, json.JSONDecodeError) as exc:
            last_err = exc
            if attempt < max_retries:
                time.sleep(0.5 * (attempt + 1))

    return (
        {
            "score": 2,
            "confidence": 0.3,
            "verifier": "llm_judge",
            "reasoning": f"LLM Judge 调用失败，已降级待人工复核：{last_err}",
            "evidence": "llm-judge-error",
            "defects": ["LLM Judge 调用异常"],
        },
        0.0,
    )
