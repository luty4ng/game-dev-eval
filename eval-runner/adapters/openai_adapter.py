"""Pure-stdlib adapters converting OpenAI chat messages and Claude Code / Codex logs to trajectory.jsonl."""

from __future__ import annotations

import json
import re
from typing import Any


_ERROR_PATTERN = re.compile(
    r"(error\s+CS\d+|Shader error[^\n]*|Exception:[^\n]*|FAIL:[^\n]*|AABB_OVERLAP[^\s;]*)",
    flags=re.IGNORECASE,
)


def extract_error_signature(text: str) -> str | None:
    match = _ERROR_PATTERN.search(text)
    if match:
        return match.group(1).strip()[:120]
    if any(token in text.lower() for token in ("traceback", "error:", "failed", "exit code 1")):
        first_line = next((line.strip() for line in text.splitlines() if line.strip()), "RUNTIME_ERROR")
        return first_line[:120]
    return None


def convert_openai_messages(messages: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Convert standard OpenAI `messages` (including `tool_calls` and `tool` roles) into trajectory steps."""
    tool_outputs: dict[str, str] = {}
    for msg in messages:
        if msg.get("role") == "tool" and msg.get("tool_call_id"):
            content = msg.get("content", "")
            tool_outputs[str(msg["tool_call_id"])] = content if isinstance(content, str) else json.dumps(content, ensure_ascii=False)

    steps: list[dict[str, Any]] = []
    step_idx = 0
    for msg in messages:
        role = msg.get("role")
        if role != "assistant":
            continue
        thought_raw = msg.get("content") or ""
        thought = thought_raw if isinstance(thought_raw, str) else json.dumps(thought_raw, ensure_ascii=False)
        tool_calls = msg.get("tool_calls") or []
        if tool_calls:
            for tc in tool_calls:
                fn = tc.get("function", {})
                name = str(fn.get("name") or tc.get("name") or "tool")
                args = fn.get("arguments", "")
                if not isinstance(args, str):
                    args = json.dumps(args, ensure_ascii=False)
                out = tool_outputs.get(str(tc.get("id", "")), "")
                sig = extract_error_signature(out)
                is_err = sig is not None
                phase = "verify" if any(k in name.lower() for k in ("verify", "test", "probe", "capture")) else "tool"
                step: dict[str, Any] = {
                    "stepIndex": step_idx,
                    "phase": phase,
                    "thought": thought or f"Call tool {name}",
                    "toolName": name[:500],
                    "toolArgs": args[:16000],
                    "toolOutput": out[:16000],
                    "isError": is_err,
                }
                if sig:
                    step["errorSignature"] = sig
                steps.append(step)
                step_idx += 1
        elif thought.strip():
            phase = "plan" if step_idx == 0 else "final"
            steps.append({
                "stepIndex": step_idx,
                "phase": phase,
                "thought": thought[:16000],
                "isError": False,
            })
            step_idx += 1
    return steps
