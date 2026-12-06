"""Python post-training dataset cleaner and exporter (DPO / SFT / GRPO-RLVR)."""

from __future__ import annotations

import hashlib
import json
from typing import Any


def _content_hash(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:16]


def _run_score(task: dict[str, Any], run: dict[str, Any]) -> tuple[float, bool]:
    marks = run.get("marks") or {}
    total = 0.0
    gate_ok = True
    for rule in task.get("rules", []):
        rid = rule["id"]
        score = marks.get(rid, {}).get("score")
        if score is not None:
            total += float(rule["weight"]) * float(score) / 4.0
        if rule.get("gate") and (score is None or int(score) < 3):
            gate_ok = False
    return round(total, 2), gate_ok


def _clean_trajectory(
    steps: list[dict[str, Any]], *, drop_error_loops: bool = True, max_output_chars: int = 1600
) -> tuple[list[dict[str, Any]], int]:
    ordered = sorted(steps, key=lambda s: int(s.get("stepIndex", 0)))
    cleaned: list[dict[str, Any]] = []
    dropped = 0
    for i, step in enumerate(ordered):
        if drop_error_loops and i > 0:
            prev = ordered[i - 1]
            same_err = (
                step.get("isError")
                and prev.get("isError")
                and step.get("errorSignature")
                and step.get("errorSignature") == prev.get("errorSignature")
            )
            if same_err:
                dropped += 1
                continue
        copied = dict(step)
        out = copied.get("toolOutput")
        if isinstance(out, str) and len(out) > max_output_chars:
            copied["toolOutput"] = f"{out[:max_output_chars]}\n...[truncated]"
        cleaned.append(copied)
    return cleaned, dropped


def _build_prompt(task: dict[str, Any]) -> str:
    reqs = "\n".join(
        f"- {r['id']} [{r['priority']}] {r['title']}: {r['description']} | 验收: {r['acceptance']}"
        for r in task.get("requirements", [])
    )
    return f"# {task.get('title', '')}\n\n{task.get('brief', '')}\n\n## 需求\n{reqs}"


def export_dataset(
    workspace: dict[str, Any],
    fmt: str,
    *,
    min_chosen_score: float = 75.0,
    min_score_gap: float = 8.0,
    require_chosen_gate: bool = True,
    drop_error_loops: bool = True,
) -> tuple[list[dict[str, Any]], dict[str, int]]:
    """Export cleaned DPO / SFT / RLVR JSONL records with funnel counters."""
    records: list[dict[str, Any]] = []
    seen: set[str] = set()
    funnel = {"totalCandidates": 0, "afterGate": 0, "afterQuality": 0, "afterDedup": 0, "droppedLoops": 0}

    for project in workspace.get("projects", []):
        task = project["task"]
        runs = project.get("runs", [])
        prompt = _build_prompt(task)

        if fmt == "dpo":
            scored = [(run, *_run_score(task, run)) for run in runs]
            for a_run, a_score, a_gate in scored:
                for b_run, b_score, _ in scored:
                    if a_run["id"] == b_run["id"] or a_score <= b_score:
                        continue
                    funnel["totalCandidates"] += 1
                    if require_chosen_gate and not a_gate:
                        continue
                    funnel["afterGate"] += 1
                    gap = round(a_score - b_score, 2)
                    if a_score < min_chosen_score or gap < min_score_gap:
                        continue
                    funnel["afterQuality"] += 1
                    a_steps, d1 = _clean_trajectory(a_run.get("trajectory", []), drop_error_loops=drop_error_loops)
                    b_steps, d2 = _clean_trajectory(b_run.get("trajectory", []), drop_error_loops=drop_error_loops)
                    funnel["droppedLoops"] += d1 + d2
                    chosen_txt = json.dumps(a_steps, ensure_ascii=False) if a_steps else a_run.get("notes", a_run["label"])
                    rejected_txt = json.dumps(b_steps, ensure_ascii=False) if b_steps else b_run.get("notes", b_run["label"])
                    h = _content_hash(f"{project['id']}|{chosen_txt}|{rejected_txt}")
                    if h in seen:
                        continue
                    seen.add(h)
                    funnel["afterDedup"] += 1
                    records.append({
                        "prompt": prompt,
                        "chosen": chosen_txt,
                        "rejected": rejected_txt,
                        "meta": {
                            "task_id": project["id"],
                            "chosen_model": a_run.get("modelId"),
                            "rejected_model": b_run.get("modelId"),
                            "chosen_score": a_score,
                            "rejected_score": b_score,
                            "score_gap": gap,
                            "content_hash": h,
                        },
                    })
        elif fmt == "sft":
            for run in runs:
                steps = run.get("trajectory", [])
                if not steps:
                    continue
                funnel["totalCandidates"] += 1
                score, gate_ok = _run_score(task, run)
                if require_chosen_gate and not gate_ok:
                    continue
                funnel["afterGate"] += 1
                if score < min_chosen_score:
                    continue
                funnel["afterQuality"] += 1
                cleaned, dropped = _clean_trajectory(steps, drop_error_loops=drop_error_loops)
                funnel["droppedLoops"] += dropped
                messages: list[dict[str, Any]] = [
                    {"role": "system", "content": f"你是 {task.get('engine', 'Unity')} 游戏开发 Agent。"},
                    {"role": "user", "content": prompt},
                ]
                for step in cleaned:
                    if step.get("toolName"):
                        cid = f"call_{step['stepIndex']}"
                        messages.append({
                            "role": "assistant",
                            "content": step.get("thought", ""),
                            "tool_calls": [{"id": cid, "type": "function", "function": {"name": step["toolName"], "arguments": step.get("toolArgs", "{}")}}],
                        })
                        messages.append({"role": "tool", "tool_call_id": cid, "name": step["toolName"], "content": step.get("toolOutput", "")})
                    else:
                        messages.append({"role": "assistant", "content": step.get("thought", "")})
                h = _content_hash(json.dumps(messages, ensure_ascii=False))
                if h in seen:
                    continue
                seen.add(h)
                funnel["afterDedup"] += 1
                records.append({"messages": messages, "meta": {"task_id": project["id"], "model_id": run.get("modelId"), "score": score, "content_hash": h}})
        elif fmt == "rlvr":
            funnel["totalCandidates"] += 1
            gates = [r for r in task.get("rules", []) if r.get("gate")]
            if require_chosen_gate and not gates:
                continue
            funnel["afterGate"] += 1
            if not task.get("rules"):
                continue
            funnel["afterQuality"] += 1
            h = _content_hash(f"{task['id']}|{json.dumps(task['rules'], ensure_ascii=False)}")
            if h in seen:
                continue
            seen.add(h)
            funnel["afterDedup"] += 1
            records.append({
                "task_id": task["id"],
                "prompt": prompt,
                "env_spec": {
                    "engine": task.get("engine"),
                    "engine_version": task.get("engineVersion"),
                    "platform": task.get("platform"),
                    "scene": task.get("scene"),
                    "seed": task.get("seed"),
                },
                "binary_gate_verifiers": [{"rule_id": r["id"], "title": r["title"], "pass_min_score": 3} for r in gates],
                "shaped_reward_rubric": {
                    "pass_threshold": task.get("passThreshold", 75),
                    "weights": [{"rule_id": r["id"], "weight": r["weight"], "gate": r.get("gate", False)} for r in task.get("rules", [])],
                },
            })
        else:
            raise ValueError(f"Unsupported dataset format: {fmt}")

    return records, funnel
