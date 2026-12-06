"""Load and verify GameEval Studio exported evaluation packages (ZIP)."""

from __future__ import annotations

from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
from typing import Any
import zipfile


class PackageValidationError(ValueError):
    """Raised when a frozen evaluation package fails integrity or schema checks."""


@dataclass(frozen=True)
class LoadedPackage:
    task_id: str
    status: str
    version: int | None
    agent_task: dict[str, Any]
    private_rubric: dict[str, Any]
    manifest: dict[str, Any]
    files: dict[str, bytes]


def load_and_verify_package(zip_path: str | Path) -> LoadedPackage:
    """Unpack a GameEval Studio ZIP and strictly verify every SHA-256 digest in manifest.json."""
    path = Path(zip_path)
    if not path.is_file():
        raise PackageValidationError(f"Package not found: {path}")

    try:
        zf = zipfile.ZipFile(path, "r")
    except zipfile.BadZipFile as exc:
        raise PackageValidationError(f"Invalid ZIP archive: {path}") from exc

    with zf:
        names = set(zf.namelist())
        if "manifest.json" not in names:
            raise PackageValidationError("Missing manifest.json in package")
        try:
            manifest = json.loads(zf.read("manifest.json").decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise PackageValidationError("manifest.json is not valid UTF-8 JSON") from exc

        declared_files = manifest.get("files")
        if not isinstance(declared_files, dict) or not declared_files:
            raise PackageValidationError("manifest.json missing non-empty 'files' checksum table")

        raw_files: dict[str, bytes] = {}
        for rel_name, expected_sha in declared_files.items():
            if rel_name not in names:
                raise PackageValidationError(f"Declared file missing from ZIP: {rel_name}")
            data = zf.read(rel_name)
            actual_sha = hashlib.sha256(data).hexdigest()
            if actual_sha != expected_sha:
                raise PackageValidationError(
                    f"SHA-256 mismatch for {rel_name}: expected {expected_sha}, got {actual_sha}"
                )
            raw_files[rel_name] = data

        # Reject unexpected extra payload files not covered by manifest.json.
        uncovered = names - set(declared_files.keys()) - {"manifest.json"}
        if uncovered:
            raise PackageValidationError(f"Uncovered files in ZIP: {sorted(uncovered)}")

        for required in ("agent/task.jsonl", "expert/rubric.private.json"):
            if required not in raw_files:
                raise PackageValidationError(f"Missing required package entry: {required}")

        agent_lines = [
            line.strip()
            for line in raw_files["agent/task.jsonl"].decode("utf-8").splitlines()
            if line.strip()
        ]
        if not agent_lines:
            raise PackageValidationError("agent/task.jsonl is empty")
        agent_record = json.loads(agent_lines[0])
        private_rubric = json.loads(raw_files["expert/rubric.private.json"].decode("utf-8"))

        if not isinstance(private_rubric.get("rules"), list) or not private_rubric["rules"]:
            raise PackageValidationError("expert/rubric.private.json contains no rules")

        return LoadedPackage(
            task_id=str(manifest.get("taskId") or private_rubric.get("taskId") or ""),
            status=str(manifest.get("status") or "draft"),
            version=manifest.get("version"),
            agent_task=agent_record.get("task", {}),
            private_rubric=private_rubric,
            manifest=manifest,
            files=raw_files,
        )
