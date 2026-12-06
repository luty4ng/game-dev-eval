"""Command-line interface for GameEval Studio automated evaluation, trajectory adaptation,
post-training dataset export, and the Semantic Layout Reference Agent.
"""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import sys
import time
import uuid
from typing import Any

from adapters.claude_codex_adapter import convert_agent_jsonl
from adapters.openai_adapter import convert_openai_messages
from export_dataset import export_dataset
from ref_agent.agent import run_semantic_layout_agent
from runner.package_loader import PackageValidationError, load_and_verify_package
from runner.verifiers.llm_judge import grade_code_rule
from runner.verifiers.unity_exec import load_probe_metrics, run_compile_check
from runner.verifiers.unity_exec import grade_deterministic_rule
from runner.verifiers.vlm_judge import grade_visual_rule


def _collect_submission_context(submission_dir: Path) -> tuple[list[Path], str, str, list[dict[str, Any]]]:
    images = sorted(
        p for p in submission_dir.rglob("*")
        if p.is_file() and p.suffix.lower() in (".png", ".jpg", ".jpeg")
    )
    code_files = sorted(
        p for p in submission_dir.rglob("*")
        if p.is_file() and p.suffix.lower() in (".cs", ".shader", ".compute", ".md")
    )
    diff_parts = [f"FILE: {p.relative_to(submission_dir)} ({p.stat().st_size} bytes)" for p in code_files[:30]]
    diff_summary = "\n".join(diff_parts)

    log_parts: list[str] = []
    for log_file in sorted(submission_dir.rglob("*.txt")) + sorted(submission_dir.rglob("*.log")):
        if log_file.is_file():
            log_parts.append(f"--- {log_file.name} ---\n{log_file.read_text(encoding='utf-8', errors='replace')[:1000]}")
    logs_summary = "\n".join(log_parts)

    trajectory: list[dict[str, Any]] = []
    traj_path = submission_dir / "trajectory.jsonl"
    if traj_path.is_file():
        trajectory = [
            json.loads(line)
            for line in traj_path.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]
    return images, diff_summary, logs_summary, trajectory


def cmd_validate_pkg(args: argparse.Namespace) -> int:
    try:
        pkg = load_and_verify_package(args.pkg)
    except PackageValidationError as exc:
        print(f"INVALID: {exc}", file=sys.stderr)
        return 1
    print(
        json.dumps(
            {
                "valid": True,
                "taskId": pkg.task_id,
                "status": pkg.status,
                "version": pkg.version,
                "rules": len(pkg.private_rubric.get("rules", [])),
                "verifiedFiles": len(pkg.files),
            },
            ensure_ascii=False,
        )
    )
    return 0


def cmd_grade(args: argparse.Namespace) -> int:
    start = time.monotonic()
    try:
        pkg = load_and_verify_package(args.pkg)
    except PackageValidationError as exc:
        print(f"INVALID PACKAGE: {exc}", file=sys.stderr)
        return 1

    submission_dir = Path(args.submission)
    if not submission_dir.is_dir():
        print(f"Submission directory not found: {submission_dir}", file=sys.stderr)
        return 1

    compile_report = run_compile_check(submission_dir, unity_exe=args.unity_exe, mock=args.mock)
    metrics = load_probe_metrics(submission_dir)
    images, diff_summary, logs_summary, trajectory = _collect_submission_context(submission_dir)
    traj_summary = f"steps={len(trajectory)}, errors={sum(1 for s in trajectory if s.get('isError'))}" if trajectory else ""

    auto_marks: dict[str, Any] = {}
    total_cost = 0.0
    for rule in pkg.private_rubric.get("rules", []):
        method = str(rule.get("method", ""))
        if method in ("自动化运行", "性能采样"):
            mark = grade_deterministic_rule(rule, compile_report, metrics)
            cost = 0.0
        elif method == "视觉检查":
            mark, cost = grade_visual_rule(rule, images, mock=args.mock)
        else:
            mark, cost = grade_code_rule(rule, diff_summary, logs_summary, traj_summary, mock=args.mock)
        auto_marks[rule["id"]] = mark
        total_cost += cost

    duration_sec = round(time.monotonic() - start, 2)
    run_payload = {
        "id": str(uuid.uuid4()),
        "label": args.label or f"{args.model_id} · 自动评测",
        "modelId": args.model_id,
        "checkpoint": args.checkpoint or "",
        "harnessVersion": "game-eval-runner/2.0",
        "source": "auto",
        "reviewer": "",
        "evaluatedAt": datetime.now(timezone.utc).isoformat().replace("+00:00", "Z"),
        "costUsd": round(total_cost, 4),
        "durationSec": duration_sec,
        "marks": {},
        "autoMarks": auto_marks,
        "failureTags": [],
        "trajectory": trajectory,
        "artifacts": [
            {"id": f"art-{i}", "label": img.name, "url": str(img.relative_to(submission_dir)).replace("\\", "/"), "kind": "screenshot"}
            for i, img in enumerate(images[:8])
        ],
        "notes": f"Automated grade via game-eval-runner ({compile_report.summary})",
    }

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(run_payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Wrote {out_path} ({len(auto_marks)} rules graded, cost=${total_cost:.4f})")
    return 0


def cmd_adapt_trajectory(args: argparse.Namespace) -> int:
    raw = Path(args.input).read_text(encoding="utf-8")
    if args.format == "openai":
        data = json.loads(raw)
        messages = data["messages"] if isinstance(data, dict) and "messages" in data else data
        steps = convert_openai_messages(messages)
    else:
        steps = convert_agent_jsonl(raw)
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(json.dumps(s, ensure_ascii=False) for s in steps) + "\n", encoding="utf-8")
    print(f"Converted {len(steps)} trajectory steps -> {out_path}")
    return 0


def cmd_export_dataset(args: argparse.Namespace) -> int:
    workspace = json.loads(Path(args.input).read_text(encoding="utf-8"))
    records, funnel = export_dataset(
        workspace,
        args.format,
        min_chosen_score=args.min_score,
        min_score_gap=args.min_gap,
        require_chosen_gate=not args.allow_failed_gate,
        drop_error_loops=not args.keep_loops,
    )
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(json.dumps(r, ensure_ascii=False) for r in records) + ("\n" if records else ""), encoding="utf-8")
    print(json.dumps({"exported": len(records), "funnel": funnel, "out": str(out_path)}, ensure_ascii=False))
    return 0


def cmd_run_ref_agent(args: argparse.Namespace) -> int:
    res = run_semantic_layout_agent(brief=args.brief, max_rounds=args.max_rounds, out_dir=args.out_dir)
    print(json.dumps({"passed": res["passed"], "steps": len(res["trajectory"]), "outDir": args.out_dir}, ensure_ascii=False))
    return 0 if res["passed"] else 1


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="eval-runner", description="GameEval Studio automated evaluation CLI")
    sub = parser.add_subparsers(dest="command", required=True)

    p_val = sub.add_parser("validate-pkg", help="Verify frozen ZIP manifest SHA-256 and rubric")
    p_val.add_argument("pkg", help="Path to exported GameEval Studio ZIP")
    p_val.set_defaults(func=cmd_validate_pkg)

    p_grade = sub.add_parser("grade", help="Run 3-tier verifiers and output eval-run.json")
    p_grade.add_argument("--pkg", required=True, help="Frozen task package ZIP")
    p_grade.add_argument("--submission", required=True, help="Submission directory")
    p_grade.add_argument("--out", required=True, help="Output eval-run.json path")
    p_grade.add_argument("--model-id", default="candidate-model", help="Model identifier")
    p_grade.add_argument("--checkpoint", default="", help="Checkpoint tag")
    p_grade.add_argument("--label", default="", help="Display label for the run")
    p_grade.add_argument("--unity-exe", default=None, help="Optional Unity Editor binary path")
    p_grade.add_argument("--mock", action="store_true", help="Run offline mock VLM/LLM judges without API calls")
    p_grade.set_defaults(func=cmd_grade)

    p_adapt = sub.add_parser("adapt-trajectory", help="Convert OpenAI/Claude/Codex logs into trajectory.jsonl")
    p_adapt.add_argument("--format", choices=("openai", "claude"), required=True)
    p_adapt.add_argument("--in", dest="input", required=True)
    p_adapt.add_argument("--out", required=True)
    p_adapt.set_defaults(func=cmd_adapt_trajectory)

    p_exp = sub.add_parser("export-dataset", help="Export cleaned DPO / SFT / RLVR JSONL from workspace backup")
    p_exp.add_argument("--in", dest="input", required=True)
    p_exp.add_argument("--format", choices=("dpo", "sft", "rlvr"), required=True)
    p_exp.add_argument("--out", required=True)
    p_exp.add_argument("--min-score", type=float, default=75.0)
    p_exp.add_argument("--min-gap", type=float, default=8.0)
    p_exp.add_argument("--allow-failed-gate", action="store_true")
    p_exp.add_argument("--keep-loops", action="store_true")
    p_exp.set_defaults(func=cmd_export_dataset)

    p_ref = sub.add_parser("run-ref-agent", help="Run the Unity Semantic Layout Reference Agent loop")
    p_ref.add_argument("--out-dir", required=True)
    p_ref.add_argument("--brief", default="集市摊位沿主路两侧对称摆放并面朝主路，两名守卫驻守南入口，互不穿模且主路净宽≥4m")
    p_ref.add_argument("--max-rounds", type=int, default=4)
    p_ref.set_defaults(func=cmd_run_ref_agent)

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    raise SystemExit(main())
