"""Verifier 1: Deterministic Unity compile / dotnet build checker and probe_metrics.json scorer."""

from __future__ import annotations

from dataclasses import dataclass, field
import json
from pathlib import Path
import re
import shutil
import subprocess
from typing import Any


@dataclass
class CompileReport:
    compiled: bool
    tool_used: str
    error_count: int
    warning_count: int
    summary: str


@dataclass
class ProbeMetrics:
    boot_ok: bool = False
    console_errors: int = 0
    avg_fps: float = 0.0
    p99_frame_ms: float = 0.0
    draw_calls: int = 0
    gc_alloc_bytes: int = 0
    custom_assertions: list[dict[str, Any]] = field(default_factory=list)


def run_compile_check(submission_dir: Path, unity_exe: str | None = None, mock: bool = False) -> CompileReport:
    """Run Unity batchmode compile or dotnet build on a submission workspace."""
    if mock:
        return CompileReport(
            compiled=True,
            tool_used="mock",
            error_count=0,
            warning_count=0,
            summary="Mock compile passed (0 errors, 0 warnings)",
        )

    csproj_files = list(submission_dir.glob("*.csproj"))
    if unity_exe and Path(unity_exe).is_file():
        cmd = [
            unity_exe,
            "-batchmode",
            "-quit",
            "-projectPath",
            str(submission_dir),
            "-logFile",
            "-",
        ]
        tool = "unity-batchmode"
    elif csproj_files and shutil.which("dotnet"):
        cmd = ["dotnet", "build", str(csproj_files[0]), "--nologo"]
        tool = "dotnet-build"
    else:
        return CompileReport(
            compiled=True,
            tool_used="probe-only",
            error_count=0,
            warning_count=0,
            summary="No local Unity/csproj found; relying on probe_metrics.json evidence",
        )

    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=300, check=False)
    output = f"{proc.stdout}\n{proc.stderr}"
    errors = len(re.findall(r"\berror\s+CS\d+|Shader error", output, flags=re.IGNORECASE))
    warnings = len(re.findall(r"\bwarning\s+CS\d+", output, flags=re.IGNORECASE))
    ok = proc.returncode == 0 and errors == 0
    return CompileReport(
        compiled=ok,
        tool_used=tool,
        error_count=errors,
        warning_count=warnings,
        summary=f"{tool} exit={proc.returncode}, errors={errors}, warnings={warnings}",
    )


def load_probe_metrics(submission_dir: Path) -> ProbeMetrics | None:
    """Parse standard probe_metrics.json emitted by Unity EvalProbeRunner."""
    candidates = [
        submission_dir / "probe_metrics.json",
        submission_dir / "Report" / "probe_metrics.json",
    ]
    for candidate in candidates:
        if candidate.is_file():
            raw = json.loads(candidate.read_text(encoding="utf-8"))
            return ProbeMetrics(
                boot_ok=bool(raw.get("boot_ok", False)),
                console_errors=int(raw.get("console_errors", 0)),
                avg_fps=float(raw.get("avg_fps", 0.0)),
                p99_frame_ms=float(raw.get("p99_frame_ms", 0.0)),
                draw_calls=int(raw.get("draw_calls", 0)),
                gc_alloc_bytes=int(raw.get("gc_alloc_bytes", 0)),
                custom_assertions=list(raw.get("custom_assertions", [])),
            )
    return None


def grade_deterministic_rule(
    rule: dict[str, Any],
    compile_report: CompileReport,
    metrics: ProbeMetrics | None,
) -> dict[str, Any]:
    """Produce a deterministic 0-4 AutoMark for automated execution & performance rules."""
    dimension = str(rule.get("dimension", ""))
    defects: list[str] = []

    if not compile_report.compiled:
        return {
            "score": 0,
            "confidence": 0.99,
            "verifier": "unity_exec",
            "reasoning": f"编译失败：{compile_report.summary}",
            "evidence": compile_report.summary,
            "defects": [f"编译错误数={compile_report.error_count}"],
        }

    if metrics is None:
        return {
            "score": 2,
            "confidence": 0.65,
            "verifier": "unity_exec",
            "reasoning": "编译检查通过，但未找到 probe_metrics.json 运行探针输出，需人工复核。",
            "evidence": compile_report.summary,
            "defects": ["缺少 probe_metrics.json 运行探针证据"],
        }

    if dimension == "可运行性":
        if not metrics.boot_ok:
            score = 1
            defects.append("Play Mode 启动失败 (boot_ok=false)")
        elif metrics.console_errors > 0:
            score = 2
            defects.append(f"运行期间存在 {metrics.console_errors} 条 Console Error")
        elif compile_report.warning_count > 0:
            score = 3
        else:
            score = 4
        return {
            "score": score,
            "confidence": 0.98,
            "verifier": "unity_exec",
            "reasoning": f"boot_ok={metrics.boot_ok}, console_errors={metrics.console_errors}, {compile_report.summary}",
            "evidence": f"boot_ok={metrics.boot_ok}; console_errors={metrics.console_errors}; avg_fps={metrics.avg_fps:.1f}",
            "defects": defects,
        }

    if dimension == "性能":
        if metrics.gc_alloc_bytes == 0 and (metrics.draw_calls == 0 or metrics.draw_calls <= 45):
            score = 4
        elif metrics.gc_alloc_bytes == 0:
            score = 3
            defects.append(f"DrawCall 偏高 ({metrics.draw_calls})")
        elif metrics.gc_alloc_bytes <= 1024:
            score = 2
            defects.append(f"存在小额每帧 GC ({metrics.gc_alloc_bytes} B/frame)")
        else:
            score = 1
            defects.append(f"每帧 GC 过高 ({metrics.gc_alloc_bytes} B/frame)")
        return {
            "score": score,
            "confidence": 0.95,
            "verifier": "unity_exec",
            "reasoning": f"稳态 GC={metrics.gc_alloc_bytes}B/frame, DrawCalls={metrics.draw_calls}, P99={metrics.p99_frame_ms:.2f}ms",
            "evidence": f"gc_alloc_bytes={metrics.gc_alloc_bytes}; draw_calls={metrics.draw_calls}; p99_frame_ms={metrics.p99_frame_ms:.2f}",
            "defects": defects,
        }

    # Custom assertion rules (functional / stability / interaction).
    assertions = metrics.custom_assertions
    if assertions:
        passed = sum(1 for item in assertions if item.get("passed"))
        failed_names = [str(item.get("name", "assertion")) for item in assertions if not item.get("passed")]
        ratio = passed / len(assertions)
        if ratio == 1.0:
            score = 4
        elif ratio >= 0.75:
            score = 3
        elif ratio >= 0.4:
            score = 2
        elif ratio > 0:
            score = 1
        else:
            score = 0
        defects.extend(f"断言失败: {name}" for name in failed_names)
        return {
            "score": score,
            "confidence": 0.94,
            "verifier": "unity_exec",
            "reasoning": f"自动化探针断言通过 {passed}/{len(assertions)}",
            "evidence": f"custom_assertions={passed}/{len(assertions)}",
            "defects": defects,
        }

    return {
        "score": 3 if metrics.boot_ok and metrics.console_errors == 0 else 1,
        "confidence": 0.78,
        "verifier": "unity_exec",
        "reasoning": "基础运行探针通过，但未提供该规则对应的定制断言。",
        "evidence": f"boot_ok={metrics.boot_ok}; console_errors={metrics.console_errors}",
        "defects": [],
    }
