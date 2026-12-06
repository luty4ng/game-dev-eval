"""End-to-end pytest suite for game-eval-runner (M2, M3, M5, M6)."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import sys
import zipfile

import pytest

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from adapters.claude_codex_adapter import convert_agent_jsonl
from adapters.openai_adapter import convert_openai_messages
from export_dataset import export_dataset
from ref_agent.agent import run_semantic_layout_agent
from runner.cli import main as cli_main
from runner.package_loader import PackageValidationError, load_and_verify_package
from runner.verifiers.vlm_judge import grade_visual_rule


def _create_frozen_zip(path: Path) -> Path:
    files = {
        "agent/task.jsonl": json.dumps(
            {"schemaVersion": 1, "format": "game-eval-studio-agent", "status": "v1", "task": {"id": "t1", "title": "Terrain"}}
        ) + "\n",
        "expert/rubric.private.json": json.dumps(
            {
                "schemaVersion": 1,
                "taskId": "t1",
                "passThreshold": 75,
                "rules": [
                    {"id": "RULE-001", "title": "编译与运行", "dimension": "可运行性", "method": "自动化运行", "weight": 30, "gate": True, "evidence": "log", "anchors": ["0", "1", "2", "3", "4"]},
                    {"id": "RULE-002", "title": "视觉连续性", "dimension": "视觉表现", "method": "视觉检查", "weight": 40, "gate": False, "evidence": "png", "anchors": ["0", "1", "2", "3", "4"]},
                    {"id": "RULE-003", "title": "代码结构", "dimension": "工程质量", "method": "静态检查", "weight": 30, "gate": False, "evidence": "diff", "anchors": ["0", "1", "2", "3", "4"]},
                ],
            }
        ),
    }
    hashes = {name: hashlib.sha256(content.encode("utf-8")).hexdigest() for name, content in files.items()}
    manifest = {"schemaVersion": 1, "taskId": "t1", "version": 1, "status": "frozen", "files": hashes}
    with zipfile.ZipFile(path, "w") as zf:
        for name, content in files.items():
            zf.writestr(name, content)
        zf.writestr("manifest.json", json.dumps(manifest))
    return path


def test_package_loader_verifies_sha256_and_rejects_tampering(tmp_path: Path):
    pkg_path = _create_frozen_zip(tmp_path / "valid.zip")
    loaded = load_and_verify_package(pkg_path)
    assert loaded.task_id == "t1"
    assert loaded.status == "frozen"
    assert len(loaded.private_rubric["rules"]) == 3

    # Tamper 1 byte inside expert/rubric.private.json
    tampered = tmp_path / "tampered.zip"
    with zipfile.ZipFile(pkg_path, "r") as src, zipfile.ZipFile(tampered, "w") as dst:
        for item in src.infolist():
            raw = src.read(item.filename)
            if item.filename == "expert/rubric.private.json":
                raw = raw + b" "
            dst.writestr(item.filename, raw)
    with pytest.raises(PackageValidationError, match="SHA-256 mismatch"):
        load_and_verify_package(tampered)


def test_cli_grade_end_to_end_with_mock_verifiers(tmp_path: Path):
    pkg_path = _create_frozen_zip(tmp_path / "task.zip")
    sub_dir = tmp_path / "submission_sol"
    sub_dir.mkdir()
    (sub_dir / "Sol_Terrain.cs").write_text("public class SolTerrain {}", encoding="utf-8")
    (sub_dir / "Sol_Normal_View.png").write_bytes(b"\x89PNG\r\n\x1a\nfake")
    (sub_dir / "probe_metrics.json").write_text(
        json.dumps({"boot_ok": True, "console_errors": 0, "avg_fps": 118.5, "p99_frame_ms": 9.1, "draw_calls": 25, "gc_alloc_bytes": 0}),
        encoding="utf-8",
    )
    out_run = tmp_path / "eval-run.json"

    assert cli_main(["validate-pkg", str(pkg_path)]) == 0
    assert cli_main(["grade", "--pkg", str(pkg_path), "--submission", str(sub_dir), "--model-id", "gpt-5.6-sol", "--out", str(out_run), "--mock"]) == 0

    graded = json.loads(out_run.read_text(encoding="utf-8"))
    assert graded["modelId"] == "gpt-5.6-sol"
    assert graded["source"] == "auto"
    assert graded["autoMarks"]["RULE-001"]["score"] == 4
    assert graded["autoMarks"]["RULE-001"]["verifier"] == "unity_exec"
    assert graded["autoMarks"]["RULE-002"]["verifier"] == "vlm_judge"
    assert graded["autoMarks"]["RULE-003"]["verifier"] == "llm_judge"


def test_vlm_mock_distinguishes_luna_seam_from_terra_clean(tmp_path: Path):
    luna = tmp_path / "Luna_GpuTerrain_Normal.png"
    terra = tmp_path / "Terra_Normal.png"
    luna.write_bytes(b"fake")
    terra.write_bytes(b"fake")
    rule = {"id": "RULE-003", "title": "LOD 接缝", "anchors": ["0", "1", "2", "3", "4"]}
    luna_mark, _ = grade_visual_rule(rule, [luna], mock=True)
    terra_mark, _ = grade_visual_rule(rule, [terra], mock=True)
    assert terra_mark["score"] > luna_mark["score"]
    assert luna_mark["defects"]


def test_trajectory_adapters_openai_and_claude():
    openai_msgs = [
        {"role": "assistant", "content": "先规划 7 级 Clipmap"},
        {"role": "assistant", "content": "编译工程", "tool_calls": [{"id": "c1", "function": {"name": "unity_compile", "arguments": "{}"}}]},
        {"role": "tool", "tool_call_id": "c1", "content": "error CS0117: RenderParams.layerMask missing"},
        {"role": "assistant", "content": "修复并复检", "tool_calls": [{"id": "c2", "function": {"name": "unity_verify", "arguments": "{}"}}]},
        {"role": "tool", "tool_call_id": "c2", "content": "PASS: 0 errors"},
    ]
    steps = convert_openai_messages(openai_msgs)
    assert len(steps) == 3
    assert steps[1]["isError"] is True
    assert "CS0117" in steps[1]["errorSignature"]
    assert steps[2]["phase"] == "verify" and steps[2]["isError"] is False

    claude_jsonl = "\n".join([
        json.dumps({"type": "assistant", "message": {"content": [{"type": "text", "text": "检查场景"}, {"type": "tool_use", "id": "tu1", "name": "verify_layout", "input": {"min": 4}}]}}),
        json.dumps({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "tu1", "content": "FAIL: AABB_OVERLAP Stall_E1 vs LampPost_E1", "is_error": True}]}}),
    ])
    c_steps = convert_agent_jsonl(claude_jsonl)
    assert len(c_steps) == 1
    assert c_steps[0]["isError"] is True
    assert "AABB_OVERLAP" in c_steps[0]["errorSignature"]


def test_python_dataset_exporter_filters_and_deduplicates():
    ws = {
        "schemaVersion": 1,
        "projects": [
            {
                "id": "p1",
                "task": {
                    "id": "p1",
                    "title": "Test",
                    "brief": "Brief",
                    "engine": "Unity",
                    "engineVersion": "6000.5.5f1",
                    "platform": "Windows",
                    "scene": "Main.unity",
                    "seed": "42",
                    "passThreshold": 75,
                    "requirements": [{"id": "REQ-001", "priority": "P0", "title": "Run", "description": "d", "acceptance": "a"}],
                    "rules": [{"id": "RULE-001", "title": "Run", "weight": 100, "gate": True}],
                },
                "runs": [
                    {"id": "r1", "label": "Good", "modelId": "m1", "marks": {"RULE-001": {"score": 4, "evidence": "ok"}}, "trajectory": [
                        {"stepIndex": 0, "phase": "tool", "thought": "e1", "toolName": "c", "toolArgs": "{}", "toolOutput": "err", "isError": True, "errorSignature": "E1"},
                        {"stepIndex": 1, "phase": "tool", "thought": "e2", "toolName": "c", "toolArgs": "{}", "toolOutput": "err", "isError": True, "errorSignature": "E1"},
                        {"stepIndex": 2, "phase": "final", "thought": "fixed", "isError": False},
                    ]},
                    {"id": "r2", "label": "Bad", "modelId": "m2", "marks": {"RULE-001": {"score": 1, "evidence": "fail"}}, "trajectory": []},
                ],
            }
        ],
    }
    dpo_records, dpo_funnel = export_dataset(ws, "dpo", min_chosen_score=75, min_score_gap=10)
    assert len(dpo_records) == 1
    assert dpo_funnel["droppedLoops"] == 1

    sft_records, _ = export_dataset(ws, "sft", min_chosen_score=75)
    assert len(sft_records) == 1
    assert sft_records[0]["messages"][0]["role"] == "system"

    rlvr_records, _ = export_dataset(ws, "rlvr")
    assert len(rlvr_records) == 1
    assert len(rlvr_records[0]["binary_gate_verifiers"]) == 1


def test_semantic_layout_reference_agent_self_corrects_collision(tmp_path: Path):
    out_dir = tmp_path / "ref-agent-out"
    res = run_semantic_layout_agent(out_dir=out_dir)
    assert res["passed"] is True
    assert res["probe_metrics"]["boot_ok"] is True
    assert all(a["passed"] for a in res["probe_metrics"]["custom_assertions"])
    # Must show Round 1 collision detected -> Working Memory -> Round 2 self-correction pass
    error_steps = [s for s in res["trajectory"] if s["isError"]]
    assert len(error_steps) == 1
    assert "AABB_OVERLAP" in error_steps[0]["errorSignature"]
    assert len(res["layout_result"]["memory_violations"]) == 1
    assert (out_dir / "trajectory.jsonl").is_file()
    assert (out_dir / "probe_metrics.json").is_file()
    assert (out_dir / "layout_result.json").is_file()
