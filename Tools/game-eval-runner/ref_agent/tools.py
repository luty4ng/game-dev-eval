"""Scene Tool Layer: deterministic spatial environment & verifier mirroring Unity SemanticLayoutProbe."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from ref_agent.memory import Box2D


@dataclass
class VerificationResult:
    passed: bool
    overlap_count: int
    corridor_clear: bool
    semantic_passed: int
    semantic_total: int
    violations: list[dict[str, Any]]


class SceneEnvironment:
    """Deterministic white-box street scene (with static streetlamps) mirroring Unity MCP layout tools."""

    def __init__(self, min_corridor_width: float = 4.0) -> None:
        self.min_corridor_width = min_corridor_width
        self.static_obstacles: dict[str, Box2D] = {
            "LampPost_E1": Box2D("LampPost_E1", "lamp_post", 4.5, 4.2, 1.0, 1.0, 0.0),
            "LampPost_W1": Box2D("LampPost_W1", "lamp_post", -4.5, -8.5, 1.0, 1.0, 0.0),
        }
        self.props: dict[str, Box2D] = {}

    def place_props_batch(self, items: list[Box2D]) -> str:
        for item in items:
            self.props[item.id] = item
        return f"Placed {len(items)} props: {', '.join(item.id for item in items)}"

    def move_prop(self, prop_id: str, x: float, z: float, yaw: float) -> str:
        existing = self.props[prop_id]
        self.props[prop_id] = Box2D(existing.id, existing.kind, x, z, existing.size_x, existing.size_z, yaw)
        return f"Updated {prop_id} -> pos=({x:.2f}, 0, {z:.2f}), yaw={yaw:.1f}"

    def inspect_bounds(self, obstacle_id: str) -> dict[str, Any]:
        box = self.static_obstacles[obstacle_id]
        return {
            "id": box.id,
            "kind": box.kind,
            "x": box.x,
            "z": box.z,
            "size_x": box.size_x,
            "size_z": box.size_z,
        }

    def verify_layout(self) -> VerificationResult:
        violations: list[dict[str, Any]] = []
        overlap_count = 0
        corridor_half = self.min_corridor_width / 2.0
        corridor_clear = True

        all_props = list(self.props.values())
        for i, prop in enumerate(all_props):
            # Check central road corridor clearance.
            if prop.min_x < corridor_half and prop.max_x > -corridor_half:
                corridor_clear = False
                violations.append({
                    "signature": f"CORRIDOR_BLOCKED:{prop.id}",
                    "prop_id": prop.id,
                    "obstacle_id": "MainRoad",
                    "detail": f"{prop.id} encroaches central {self.min_corridor_width}m road corridor",
                })
            # Check static obstacle collisions.
            for obs in self.static_obstacles.values():
                if prop.overlaps(obs):
                    overlap_count += 1
                    violations.append({
                        "signature": f"AABB_OVERLAP:{prop.id}:{obs.id}",
                        "prop_id": prop.id,
                        "obstacle_id": obs.id,
                        "detail": f"AABB_OVERLAP between {prop.id}({prop.x:.1f},{prop.z:.1f}) and {obs.id}({obs.x:.1f},{obs.z:.1f})",
                    })
            # Check prop-to-prop collisions.
            for other in all_props[i + 1 :]:
                if prop.overlaps(other):
                    overlap_count += 1
                    violations.append({
                        "signature": f"AABB_OVERLAP:{prop.id}:{other.id}",
                        "prop_id": prop.id,
                        "obstacle_id": other.id,
                        "detail": f"AABB_OVERLAP between {prop.id} and {other.id}",
                    })

        # Semantic orientation & road-side assertions.
        semantic_passed = 0
        for prop in all_props:
            ok = False
            if prop.kind == "market_stall":
                if prop.x < -3.0 and abs(prop.yaw - 90.0) <= 15.0:
                    ok = True
                elif prop.x > 3.0 and abs(prop.yaw + 90.0) <= 15.0:
                    ok = True
            elif prop.kind == "guard":
                if 2.0 <= abs(prop.x) <= 4.5 and -13.5 <= prop.z <= -10.5 and abs(prop.yaw) <= 15.0:
                    ok = True
            if ok:
                semantic_passed += 1
            else:
                violations.append({
                    "signature": f"SEMANTIC_ERR:{prop.id}",
                    "prop_id": prop.id,
                    "obstacle_id": "SemanticRule",
                    "detail": f"{prop.id} violates semantic placement/facing rule",
                })

        passed = overlap_count == 0 and corridor_clear and semantic_passed == len(all_props)
        return VerificationResult(
            passed=passed,
            overlap_count=overlap_count,
            corridor_clear=corridor_clear,
            semantic_passed=semantic_passed,
            semantic_total=len(all_props),
            violations=violations,
        )
