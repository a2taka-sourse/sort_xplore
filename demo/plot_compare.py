"""Minimal visualization demo for sort_xplore v2 (requires matplotlib)."""
import subprocess
import sys

def main() -> None:
    res = subprocess.run(
        ["cargo", "run", "--release", "--", "compare"],
        capture_output=True,
        text=True,
        check=True,
    )
    print(res.stdout)

if __name__ == "__main__":
    main()
