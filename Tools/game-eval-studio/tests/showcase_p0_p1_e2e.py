"""End-to-end Playwright verification for /demo Showcase, Multi-Run Compare, Trajectory Inspector,
Human-AI Calibration, Post-Training Dataset Export, and Tutorial Screenshot Capture.
"""
from __future__ import annotations

import json
from pathlib import Path
from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[1]
SHOTS = ROOT / "docs" / "screenshots"
SHOTS.mkdir(parents=True, exist_ok=True)
URL = "http://127.0.0.1:3000"

errors: list[str] = []
checks: list[str] = []


def passed(msg: str) -> None:
    checks.append(msg)
    print("PASS " + msg)


with sync_playwright() as p:
    browser = p.chromium.launch(headless=True)
    ctx = browser.new_context(viewport={"width": 1440, "height": 960}, accept_downloads=True)
    page = ctx.new_page()
    page.on("pageerror", lambda e: errors.append(f"pageerror: {e}"))
    page.on("console", lambda m: errors.append(f"console.error: {m.text}") if m.type == "error" else None)

    # 1. Login page offers Showcase entry without auth
    page.goto(f"{URL}/")
    page.wait_for_load_state("networkidle")
    expect(page.get_by_role("heading", name="登录评测工作台")).to_be_visible()
    expect(page.get_by_role("button", name="免登录体验公开案例（Showcase）")).to_be_visible()
    page.screenshot(path=str(SHOTS / "tutorial-login.png"))
    passed("login screen renders cleanly with Showcase CTA")

    # 2. Enter /demo directly with zero 401/500 errors
    page.goto(f"{URL}/demo")
    page.wait_for_load_state("networkidle")
    expect(page.get_by_text("公开演示模式（只读）", exact=True)).to_be_visible()
    expect(page.get_by_role("heading", name="GPU Driven Procedural Terrain（三模型真实评测）")).to_be_visible()
    expect(page.get_by_text("模型 × 维度横向对比矩阵")).to_be_visible()
    expect(page.locator(".data-table").get_by_text("Sol · RenderPrimitives + 7级 Clipmap")).to_be_visible()
    expect(page.get_by_text("Failure Mode 失败模式归因分布")).to_be_visible()
    page.screenshot(path=str(SHOTS / "tutorial-compare.png"), full_page=True)
    passed("/demo Showcase loads comparison matrix, failure breakdown & visual evidence with zero auth errors")

    # 3. Single Run Human-AI Calibration view
    page.get_by_role("tab", name="单 Run 校准打分").click()
    expect(page.get_by_text("人机校准一致率")).to_be_visible()
    expect(page.get_by_text("AI 预评 (vlm_judge)")).to_be_visible()
    page.evaluate("window.scrollTo(0, 360)")
    page.wait_for_timeout(120)
    page.screenshot(path=str(SHOTS / "tutorial-calibration.png"))
    passed("single run calibration view shows AI pre-scores, confidence & agreement metrics")

    # 4. Trajectory Inspector & Step-level Failure Jump
    page.get_by_role("tab", name="多模型对比").click()
    page.locator(".jump-chip", has_text="gpt-5.6-luna · Step #4").click()
    expect(page.locator("#traj-step-4")).to_be_visible()
    expect(page.get_by_text("重复循环率")).to_be_visible()
    page.screenshot(path=str(SHOTS / "tutorial-trajectory.png"))
    passed("failure mode jump chip navigates directly to Trajectory Inspector and highlights exact step")

    # 5. Switch to Semantic Layout Reference Agent task & verify self-correction trajectory
    page.locator(".project-link", has_text="Unity 场景语义布点 Reference Agent").click()
    expect(page.locator(".data-table").get_by_text("RefAgent-v2（带 Working Memory 自修复）")).to_be_visible()
    page.get_by_role("tab", name="轨迹回放").click()
    expect(page.get_by_text("AABB_OVERLAP:Stall_E1:LampPost_E1")).to_be_visible()
    expect(page.get_by_text("写入 Working Memory")).to_be_visible()
    page.evaluate("window.scrollTo(0, 220)")
    page.wait_for_timeout(120)
    page.screenshot(path=str(SHOTS / "tutorial-ref-agent.png"))
    passed("Semantic Layout Reference Agent self-correction trajectory renders clearly")

    # 6. Post-Training Dataset Export (DPO / SFT / RLVR) live funnel & download
    page.get_by_role("navigation", name="评测制作流程").get_by_role("button", name="版本与导出").click()
    expect(page.get_by_text("评测驱动后训练数据导出")).to_be_visible()
    expect(page.get_by_text("清洗过滤漏斗")).to_be_visible()
    with page.expect_download() as dl:
        page.get_by_role("button", name="导出 dpo.jsonl", exact=False).click()
    dpo_path = ROOT / "test-results" / "showcase-dpo.jsonl"
    dl.value.save_as(str(dpo_path))
    lines = [json.loads(line) for line in dpo_path.read_text(encoding="utf-8").splitlines() if line.strip()]
    assert len(lines) >= 3 and all("prompt" in r and "chosen" in r and "rejected" in r for r in lines)
    page.screenshot(path=str(SHOTS / "tutorial-dataset-export.png"))

    page.get_by_role("button", name="SFT 多轮轨迹数据", exact=False).click()
    expect(page.get_by_role("button", name="导出 sft_trajectory.jsonl", exact=False)).to_be_enabled()
    page.get_by_role("button", name="GRPO / RLVR 可验证奖励任务", exact=False).click()
    expect(page.get_by_role("button", name="导出 rlvr_tasks.jsonl", exact=False)).to_be_enabled()
    passed("DPO / SFT / RLVR dataset export funnel and real JSONL download work in Showcase")

    # 7. Task Authoring & Quality Panel screenshot
    page.get_by_role("navigation", name="评测制作流程").get_by_role("button", name="评测规则").click()
    expect(page.get_by_text("标准已就绪")).to_be_visible()
    page.screenshot(path=str(SHOTS / "tutorial-rules.png"))
    passed("rules & quality panel verified")

    # 8. Mobile responsiveness (375px) zero horizontal overflow
    page.set_viewport_size({"width": 375, "height": 812})
    page.get_by_role("navigation", name="评测制作流程").get_by_role("button", name="专家试评").click()
    page.wait_for_timeout(150)
    assert page.evaluate("document.documentElement.scrollWidth <= window.innerWidth + 1"), "Mobile overflow in /demo"
    page.screenshot(path=str(SHOTS / "tutorial-mobile.png"))
    passed("375px mobile viewport has zero horizontal overflow")

    assert not errors, f"Uncaught errors in /demo: {errors}"
    ctx.close()
    browser.close()

print(f"{len(checks)} Showcase P0/P1 browser checks passed; 0 errors.")
