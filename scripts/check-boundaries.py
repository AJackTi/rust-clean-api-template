#!/usr/bin/env python3
"""Verify the clean-architecture dependency rule from `cargo metadata`.

Each crate directory is assigned the set of workspace crates it may depend on.
Crates are matched by directory, not package name, so the check keeps working
after `scripts/fill-template.sh` renames the project.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

# Allowed internal dependencies for each crate directory (relative to the workspace root).
LAYER_RULES: dict[str, set[str]] = {
    "crates/domain": set(),
    "crates/application": {"crates/domain"},
    "crates/infrastructure": {"crates/domain"},
    "crates/api": {"crates/domain", "crates/application"},
    "crates/server": {
        "crates/domain",
        "crates/application",
        "crates/infrastructure",
        "crates/api",
    },
}


def main() -> int:
    metadata = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--no-deps", "--format-version", "1"], text=True
        )
    )
    workspace_root = Path(metadata["workspace_root"]).resolve()
    packages = metadata["packages"]

    # Map workspace package names to their crate directory relative to the workspace root.
    package_dirs: dict[str, str] = {}
    for package in packages:
        manifest_dir = Path(package["manifest_path"]).resolve().parent
        package_dirs[package["name"]] = manifest_dir.relative_to(workspace_root).as_posix()

    violations: list[str] = []
    for package in packages:
        name = package["name"]
        crate_dir = package_dirs[name]
        allowed = LAYER_RULES.get(crate_dir)
        if allowed is None:
            violations.append(
                f"{name} ({crate_dir}) is not listed in scripts/check-boundaries.py; "
                "add its layer rule before merging"
            )
            continue
        for dependency in package["dependencies"]:
            dep_name = dependency["name"]
            if dep_name not in package_dirs:
                continue  # external dependency
            dep_dir = package_dirs[dep_name]
            if dep_dir not in allowed:
                kind = dependency.get("kind") or "normal"
                violations.append(
                    f"{name} ({crate_dir}) must not depend on {dep_name} ({dep_dir}) [{kind}]"
                )

    if violations:
        print("architecture boundary violations:", file=sys.stderr)
        for violation in violations:
            print(f"  - {violation}", file=sys.stderr)
        return 1

    print(
        f"boundary check passed: {len(packages)} workspace crates respect "
        "domain <- application <- infrastructure/http <- server"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
