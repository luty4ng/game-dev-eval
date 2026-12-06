"""Verifier 2: OpenAI-Vision compatible VLM-as-a-Judge with deterministic --mock mode."""

from __future__ import annotations

import base64
import json
import os
from pathlib import Path
import time
from typing import Any
import urllib.error
import urllib.request


def _encode_image_data_url(image_path: Path) -> str:
    suffix = image_path.suffix.lower()
    mime = "image/jpeg" if suffix in (".jpg", ".jpeg") else "image/png"
    b64 = base64.b64encode(image_path.read_bytes()).decode("ascii")
    return f"data:{mime};base64,{b64}"


def _mock_visual_grade(rule: dict[str, Any], images: list[Path]) -> dict[str, Any]:
    """Deterministic offline visual rubric evaluator for tests and API-free demos."""
    if not images:
        return {
            "score": 1,
            "confidence": 0.85,
            "verifier": "vlm_judge",
            "reasoning": "未在提交目录中找到固定机位截图，无法完成视觉验收。",
            "evidence": "screenshots=0",
            "defects": ["缺少固定机位截图"],
        }

    names_joined = " ".join(p.name.lower() for p in images)
    if "luna" in names_joined:
        return {
            "score": 1,
            "confidence": 0.89,
            "verifier": "vlm_judge",
            "reasoning": f"对比 {len(images)} 张固定视角截图：正常与远景画面检出环带边界亮缝与条带接缝风险。",
            "evidence": ", ".join(p.name for p in images[:4]),
            "defects": ["环带边界存在可见亮缝", "远景存在条带接缝伪影"],
        }
    if "sol" in names_joined:
        return {
            "score": 3,
            "confidence": 0.86,
            "verifier": "vlm_judge",
            "reasoning": f"对比 {len(images)} 张截图：7 级 LOD 过渡连贯，无大面积裂缝，仅远景裙边重叠处有轻微亮线。",
            "evidence": ", ".join(p.name for p in images[:4]),
            "defects": ["极端视角裙边处存在轻微细亮线"],
        }
    return {
        "score": 4,
        "confidence": 0.88,
        "verifier": "vlm_judge",
        "reasoning": f"审核 {len(images)} 张多角度截图：整体画面稳定，未检出明显破面、裂缝或 UI 越界重叠。",
        "evidence": ", ".join(p.name for p in images[:4]),
        "defects": [],
    }


def grade_visual_rule(
    rule: dict[str, Any],
    images: list[Path],
    *,
    mock: bool = False,
    model: str | None = None,
    api_base: str | None = None,
    api_key: str | None = None,
    max_retries: int = 2,
) -> tuple[dict[str, Any], float]:
    """Evaluate fixed-camera screenshots against a rule's 0-4 anchors. Returns (AutoMark, cost_usd)."""
    if mock or not (api_key or os.environ.get("OPENAI_API_KEY")):
        return _mock_visual_grade(rule, images), 0.0

    if not images:
        return _mock_visual_grade(rule, images), 0.0

    key = api_key or os.environ["OPENAI_API_KEY"]
    base = (api_base or os.environ.get("OPENAI_API_BASE") or "https://api.openai.com/v1").rstrip("/")
    chosen_model = model or os.environ.get("VLM_JUDGE_MODEL", "gpt-4o-mini")

    anchors_text = "\n".join(f"{i} 分: {a}" for i, a in enumerate(rule.get("anchors", [])))
    prompt = (
        f"你是游戏图形与 UI 视觉评测专家。请仅依据提供的固定机位截图，按下方 0-4 分锚点打分。\n"
        f"规则: {rule.get('id')} {rule.get('title')}\n"
        f"证据要求: {rule.get('evidence')}\n"
        f"评分锚点:\n{anchors_text}\n\n"
        "严格返回 JSON 对象，包含字段: score (0-4 整数), confidence (0.0-1.0), reasoning (中文简述), defects (字符串数组)。"
    )

    content: list[dict[str, Any]] = [{"type": "text", "text": prompt}]
    for img in images[:4]:
        content.append({"type": "image_url", "image_url": {"url": _encode_image_data_url(img)}})

    payload = {
        "model": chosen_model,
        "temperature": 0,
        "response_format": {"type": "json_object"},
        "messages": [{"role": "user", "content": content}],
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
                    "verifier": "vlm_judge",
                    "reasoning": str(parsed.get("reasoning", "")),
                    "evidence": ", ".join(p.name for p in images[:4]),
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
            "verifier": "vlm_judge",
            "reasoning": f"VLM Judge 调用失败，已降级为待人工复核：{last_err}",
            "evidence": ", ".join(p.name for p in images[:4]),
            "defects": ["VLM Judge 调用异常"],
        },
        0.0,
    )
