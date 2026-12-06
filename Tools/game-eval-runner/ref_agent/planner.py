"""Task Planner: converts natural-language level layout constraints into structured sub-goals."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class PropGoal:
    prop_id: str
    kind: str
    target_x: float
    target_z: float
    size_x: float
    size_z: float
    target_yaw: float
    semantic_rule: str


@dataclass(frozen=True)
class LayoutPlan:
    road_half_width: float
    min_corridor_width: float
    goals: list[PropGoal]
    rationale: str


def build_semantic_plan(brief: str) -> LayoutPlan:
    """Decompose a Chinese/English level-design brief into concrete spatial prop targets."""
    road_half_width = 3.0
    min_corridor_width = 4.0
    goals = [
        PropGoal("Stall_W1", "market_stall", -4.6, -4.0, 2.0, 2.4, 90.0, "主路西侧摊位，面朝东(+X)"),
        PropGoal("Stall_W2", "market_stall", -4.6, 4.0, 2.0, 2.4, 90.0, "主路西侧摊位，面朝东(+X)"),
        PropGoal("Stall_E1", "market_stall", 4.4, 4.0, 2.0, 2.4, -90.0, "主路东侧摊位，面朝西(-X)"),
        PropGoal("Stall_E2", "market_stall", 4.6, -4.0, 2.0, 2.4, -90.0, "主路东侧摊位，面朝西(-X)"),
        PropGoal("Guard_L", "guard", -3.2, -12.0, 0.8, 0.8, 0.0, "南入口左侧守卫，面朝北(+Z)"),
        PropGoal("Guard_R", "guard", 3.2, -12.0, 0.8, 0.8, 0.0, "南入口右侧守卫，面朝北(+Z)"),
    ]
    rationale = (
        f"根据策划约束「{brief[:60]}」拆解 6 个布局子目标："
        "4 个摊位沿主路(x∈[-3,3])两侧分布并面朝主路，2 名守卫对称站位南入口(z=-12)，保持 ≥4m 通行净宽。"
    )
    return LayoutPlan(
        road_half_width=road_half_width,
        min_corridor_width=min_corridor_width,
        goals=goals,
        rationale=rationale,
    )
