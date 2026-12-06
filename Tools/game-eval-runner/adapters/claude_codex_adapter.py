"""Convert Claude Code / Codex / custom JSONL agent transcripts into GameEval Studio trajectory.jsonl."""

from __future__ import annotations

import json
from typing import Any

from adapters.openai_adapter import extract_error_signature


def convert_agent_jsonl(raw_jsonl: str) -> list[dict[str, Any]]:
    """Parse Claude Code / Codex style JSONL event logs into normalized trajectory steps."""
    steps: list[dict[str, Any]] = []
    pending_tools: dict[str, int] = {}

    for line in raw_jsonl.splitlines():
        line = line.strip()
        if not line:
            continue
        event = json.loads(line)
        kind = str(event.get("type") or event.get("role") or "")

        # Claude Code content blocks
        message = event.get("message") if isinstance(event.get("message"), dict) else event
        content = message.get("content")
        if isinstance(content, list):
            thought_parts: list[str] = []
            for block in content:
                if not isinstance(block, dict):
                    continue
                btype = block.get("type")
                if btype in ("text", "thinking"):
                    thought_parts.append(str(block.get("text") or block.get("thinking") or ""))
                elif btype == "tool_use":
                    idx = len(steps)
                    name = str(block.get("name", "tool"))
                    args = json.dumps(block.get("input", {}), ensure_ascii=False)
                    phase = "verify" if any(k in name.lower() for k in ("verify", "test", "probe", "build")) else "tool"
                    steps.append({
                        "stepIndex": idx,
                        "phase": phase,
                        "thought": (" ".join(thought_parts).strip() or f"Invoke {name}")[:16000],
                        "toolName": name[:500],
                        "toolArgs": args[:16000],
                        "toolOutput": "",
                        "isError": False,
                    })
                    if block.get("id"):
                        pending_tools[str(block["id"])] = idx
                    thought_parts.clear()
                elif btype == "tool_result":
                    tid = str(block.get("tool_use_id", ""))
                    out_raw = block.get("content", "")
                    out = out_raw if isinstance(out_raw, str) else json.dumps(out_raw, ensure_ascii=False)
                    sig = extract_error_signature(out)
                    is_err = bool(block.get("is_error")) or sig is not None
                    if tid in pending_tools:
                        target = steps[pending_tools[tid]]
                        target["toolOutput"] = out[:16000]
                        target["isError"] = is_err
                        if sig:
                            target["errorSignature"] = sig
            if thought_parts and "".join(thought_parts).strip():
                idx = len(steps)
                steps.append({
                    "stepIndex": idx,
                    "phase": "plan" if idx == 0 else "observe",
                    "thought": " ".join(thought_parts).strip()[:16000],
                    "isError": False,
                })
            continue

        # Codex / generic flat event fallback
        if event.get("tool_name") or event.get("toolName"):
            idx = len(steps)
            name = str(event.get("tool_name") or event.get("toolName"))
            args = event.get("tool_args") or event.get("toolArgs") or ""
            if not isinstance(args, str):
                args = json.dumps(args, ensure_ascii=False)
            out = str(event.get("tool_output") or event.get("toolOutput") or "")
            sig = event.get("errorSignature") or extract_error_signature(out)
            is_err = bool(event.get("is_error") or event.get("isError")) or sig is not None
            step: dict[str, Any] = {
                "stepIndex": idx,
                "phase": str(event.get("phase") or "tool"),
                "thought": str(event.get("thought") or f"Call {name}")[:16000],
                "toolName": name[:500],
                "toolArgs": args[:16000],
                "toolOutput": out[:16000],
                "isError": is_err,
            }
            if sig:
                step["errorSignature"] = str(sig)[:500]
            steps.append(step)
        elif kind in ("assistant", "plan", "final") and isinstance(content, str) and content.strip():
            idx = len(steps)
            steps.append({
                "stepIndex": idx,
                "phase": "plan" if idx == 0 else "final",
                "thought": content.strip()[:16000],
                "isError": False,
            })

    return steps
