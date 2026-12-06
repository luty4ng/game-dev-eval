"""Working Memory: tracks placed props, static obstacle bounds, and collision history."""

from __future__ import annotations

from dataclasses import dataclass, field


@dataclass
class Box2D:
    id: str
    kind: str
    x: float
    z: float
    size_x: float
    size_z: float
    yaw: float = 0.0

    @property
    def min_x(self) -> float:
        return self.x - self.size_x / 2.0

    @property
    def max_x(self) -> float:
        return self.x + self.size_x / 2.0

    @property
    def min_z(self) -> float:
        return self.z - self.size_z / 2.0

    @property
    def max_z(self) -> float:
        return self.z + self.size_z / 2.0

    def overlaps(self, other: Box2D, margin: float = 0.0) -> bool:
        return (
            self.min_x - margin < other.max_x
            and self.max_x + margin > other.min_x
            and self.min_z - margin < other.max_z
            and self.max_z + margin > other.min_z
        )


@dataclass
class ViolationRecord:
    round_index: int
    signature: str
    prop_id: str
    obstacle_id: str
    detail: str


@dataclass
class WorkingMemory:
    placed: dict[str, Box2D] = field(default_factory=dict)
    known_obstacles: dict[str, Box2D] = field(default_factory=dict)
    violations: list[ViolationRecord] = field(default_factory=list)
    forbidden_spots: dict[str, list[tuple[float, float]]] = field(default_factory=dict)

    def record_placement(self, box: Box2D) -> None:
        self.placed[box.id] = box

    def record_obstacle(self, box: Box2D) -> None:
        self.known_obstacles[box.id] = box

    def record_violation(self, record: ViolationRecord) -> None:
        self.violations.append(record)
        if record.prop_id in self.placed:
            cur = self.placed[record.prop_id]
            self.forbidden_spots.setdefault(record.prop_id, []).append((round(cur.x, 2), round(cur.z, 2)))

    def compute_safe_shift(self, prop_id: str, obstacle: Box2D, clearance: float = 0.6) -> tuple[float, float]:
        """Compute a non-overlapping shifted position avoiding all known obstacles and past failed coords."""
        prop = self.placed[prop_id]
        candidates = [
            (prop.x, round(obstacle.max_z + prop.size_z / 2.0 + clearance, 2)),
            (prop.x, round(obstacle.min_z - prop.size_z / 2.0 - clearance, 2)),
            (round(prop.x + (1.2 if prop.x >= 0 else -1.2), 2), prop.z),
        ]
        failed = set(self.forbidden_spots.get(prop_id, []))
        for cx, cz in candidates:
            if (cx, cz) in failed:
                continue
            probe = Box2D(prop.id, prop.kind, cx, cz, prop.size_x, prop.size_z, prop.yaw)
            collides = any(probe.overlaps(obs, margin=0.2) for obs in self.known_obstacles.values()) or any(
                oid != prop_id and probe.overlaps(other, margin=0.2) for oid, other in self.placed.items()
            )
            if not collides:
                return cx, cz
        return prop.x, round(prop.z + 3.0, 2)
