"""
30-second watchdog orchestrator on local workstation (until Friday 2026-12-11 10:00 JST).

Safety: NEVER touches bg_pancake_table10 or any non-sortnet tmux session.
  Only sessions in MANAGED may be killed (see safe_kill); bg_pancake_table10 is only observed.

Phase 1 (no file yet in ~/sortnet-puncture/hits/):
  - bg_sortnet_pareto_highwin (7 workers, auto-restart with fresh seed)
  - bg_sortnet_n18_d10_gp     (1 worker; --sym-suffix on odd restarts, asymmetric on even)
  - if bg_pancake_table10 finishes: bg_pk_freed_pareto (4 workers)

Phase 2 (first hit lands, len(sn_hits) >= 1):
  - kill bg_sortnet_pareto_highwin, bg_pk_freed_pareto, legacy bg_sortnet_pareto_36_52 / bg_sortnet_n27
  - keep alive (auto-restart with fresh seeds): bg_surge_n17 (4w), bg_surge_n18_1/2/3
  - after bg_pancake_table10 finishes: bg_pk_freed_n17 (2w, --k 6), bg_pk_freed_n18 (2w, incl. tunnel mode)
  - bg_sortnet_n18_d10_gp is left as-is (not restarted, not killed).
"""
from __future__ import annotations

import datetime
import os
import subprocess
import time

HOME = os.path.expanduser("~")
SN_DIR = os.path.join(HOME, "sortnet-puncture")
PK_DIR = os.path.join(HOME, "pancake-hunt")
SN_HITS = os.path.join(SN_DIR, "hits")
PK_HITS = os.path.join(PK_DIR, "hits")
LOG_DIR = os.path.join(HOME, "sortnet_bg_logs")
os.makedirs(LOG_DIR, exist_ok=True)

POLL_SEC = 30
JST = datetime.timezone(datetime.timedelta(hours=9))
# Friday 2026-12-11 10:00 JST (+09:00)
DEADLINE = datetime.datetime(2026, 12, 11, 10, 0, 0, tzinfo=JST)

PANCAKE = "bg_pancake_table10"  # observe only, never kill / start
PY = f"cd {SN_DIR} && .venv/bin/python -u"

# Sessions this orchestrator is allowed to kill. Nothing else, ever.
KILLABLE = frozenset({
    "bg_sortnet_pareto_highwin",
    "bg_pk_freed_pareto",
    "bg_sortnet_pareto_36_52",
    "bg_sortnet_n27",
})

HIGHWIN_TARGETS = "N21L100D12 N25L131D13 N27L148D14 N36L228D16 N43L304D17 N44L311D17 N49L365D19"
FREED_PARETO_TARGETS = "N53L411D20 N61L497D20 N21L100D12 N44L311D17"


def now_jst() -> datetime.datetime:
    return datetime.datetime.now(JST)


def log(msg: str) -> None:
    print(f"[orch {now_jst().isoformat()}] {msg}", flush=True)


def tmux_exists(session: str) -> bool:
    r = subprocess.run(["tmux", "has-session", "-t", session], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return r.returncode == 0


def safe_kill(session: str) -> None:
    if session not in KILLABLE:
        log(f"REFUSED to kill {session} (not in KILLABLE)")
        return
    if tmux_exists(session):
        log(f"killing {session}")
        subprocess.run(["tmux", "kill-session", "-t", session], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def tmux_start(session: str, cmd: str, log_name: str) -> None:
    if session == PANCAKE:
        raise RuntimeError("must not start/touch bg_pancake_table10")
    log_path = os.path.join(LOG_DIR, f"{log_name}.log")
    wrapped = f"bash -lc '{cmd} >> {log_path} 2>&1'"
    subprocess.run(["tmux", "new-session", "-d", "-s", session, wrapped], check=False)


def list_hits(path: str) -> list[str]:
    """Any regular file counts as a hit for the sortnet dir; *.txt for pancake."""
    if not os.path.isdir(path):
        return []
    files = sorted(f for f in os.listdir(path) if os.path.isfile(os.path.join(path, f)))
    return files if path == SN_HITS else [f for f in files if f.endswith(".txt")]


class Seeds:
    """Fresh, monotonically changing seed per (job, restart)."""

    def __init__(self) -> None:
        self.count: dict[str, int] = {}

    def next(self, key: str, base: int, step: int = 1000) -> int:
        self.count[key] = self.count.get(key, 0) + 1
        return base + self.count[key] * step


def main() -> None:
    seeds = Seeds()
    phase2 = False
    pancake_done = False
    gp_restarts = 0
    log(f"start deadline={DEADLINE.isoformat()} poll={POLL_SEC}s")

    def ensure(session: str, build_cmd, log_name: str, seed_key: str, base: int, step: int = 1000) -> None:
        """Start the session if absent. build_cmd(seed) -> shell command."""
        if tmux_exists(session):
            return
        sd = seeds.next(seed_key, base, step)
        log(f"(re)starting {session} seed={sd}")
        tmux_start(session, build_cmd(sd), log_name)

    while now_jst() < DEADLINE:
        sn_hits = list_hits(SN_HITS)
        pk_hits = list_hits(PK_HITS)
        if pk_hits:
            log(f"PANCAKE HITS DETECTED ({len(pk_hits)}): {pk_hits}")

        if not pancake_done and not tmux_exists(PANCAKE):
            pancake_done = True
            log(f"{PANCAKE} finished (phase2={phase2})")

        if len(sn_hits) >= 1 and not phase2:
            phase2 = True
            log(f"=== PARETO HIT DETECTED: {sn_hits} -> PHASE 2 ===")
            for s in ("bg_sortnet_pareto_highwin", "bg_pk_freed_pareto",
                      "bg_sortnet_pareto_36_52", "bg_sortnet_n27"):
                safe_kill(s)
            time.sleep(2)

        if not phase2:
            # ---- Phase 1 ----
            ensure(
                "bg_sortnet_pareto_highwin",
                lambda sd: (f"{PY} sortnet_pareto_large.py --targets-dir targets_33_64 --targets {HIGHWIN_TARGETS} "
                            f"--k-choices 6 7 8 9 10 --workers 7 --time-limit 86400 --seed {sd} --hit-dir hits"),
                "sortnet_pareto_highwin", "highwin", 2026,
            )

            if not tmux_exists("bg_sortnet_n18_d10_gp"):
                gp_restarts += 1
                gp_seed = seeds.next("gp", 42, 137)
                sym = " --sym-suffix" if gp_restarts % 2 == 1 else ""
                log(f"(re)starting bg_sortnet_n18_d10_gp seed={gp_seed} restart#{gp_restarts} sym={bool(sym)}")
                tmux_start(
                    "bg_sortnet_n18_d10_gp",
                    f"{PY} sortnet_depth_c_hybrid.py --mode dfpn --n 18 --depth 10 --prefix-layers 6{sym} "
                    f"--branch-factor 12 --max-probes 10000 --conf-budget 20000 --time-limit 21600 "
                    f"--seed {gp_seed} --emit-lean best_n18_d10_gp_s{gp_seed}.lean",
                    "sortnet_n18_d10_gp",
                )

            if pancake_done:
                ensure(
                    "bg_pk_freed_pareto",
                    lambda sd: (f"{PY} sortnet_pareto_large.py --targets-dir targets_33_64 --targets {FREED_PARETO_TARGETS} "
                                f"--k-choices 6 7 8 9 10 --workers 4 --time-limit 86400 --seed {sd} --hit-dir hits"),
                    "pk_freed_pareto", "pk_freed_pareto", 5050,
                )
        else:
            # ---- Phase 2 ----
            ensure(
                "bg_surge_n17",
                lambda sd: (f"{PY} sortnet_puncture.py --n 17 --input-files target_N17L71D12.txt "
                            f"target_N17L71D12_alt.txt target_N17L72D11.txt --k 5 --trials 50000 --workers 4 "
                            f"--seed {sd} --hit-dir hits --emit-lean best_n17_surge.lean"),
                "surge_n17", "n17", 777,
            )
            for idx, flags in ((1, "--prefix-layers 6 --sym-suffix"), (2, "--prefix-layers 6"), (3, "--prefix-layers 5")):
                ensure(
                    f"bg_surge_n18_{idx}",
                    lambda sd, flags=flags, idx=idx: (
                        f"{PY} sortnet_depth_c_hybrid.py --mode dfpn --n 18 --depth 10 {flags} "
                        f"--branch-factor 12 --max-probes 10000 --conf-budget 20000 --time-limit 140000 "
                        f"--seed {sd} --emit-lean best_n18_d10_s{sd}.lean"),
                    f"surge_n18_{idx}", f"n18_{idx}", idx * 101, 1000,
                )

            if pancake_done:
                ensure(
                    "bg_pk_freed_n17",
                    lambda sd: (f"{PY} sortnet_puncture.py --n 17 --input-file target_N17L71D12.txt --k 6 "
                                f"--trials 30000 --workers 2 --seed {sd} --hit-dir hits "
                                f"--emit-lean best_n17_pkfreed.lean"),
                    "pk_freed_n17", "pk_n17", 999,
                )
                # 2 workers total for n18: one df-pn, one tunnel
                ensure(
                    "bg_pk_freed_n18",
                    lambda sd: (
                        f"{PY} sortnet_depth_c_hybrid.py --mode dfpn --n 18 --depth 10 --prefix-layers 5 "
                        f"--branch-factor 12 --max-probes 10000 --conf-budget 20000 --time-limit 140000 "
                        f"--seed {sd} --emit-lean best_n18_pkfreed_s{sd}.lean"),
                    "pk_freed_n18", "pk_n18", 303,
                )
                ensure(
                    "bg_pk_freed_n18_tunnel",
                    lambda sd: (
                        f"{PY} sortnet_depth_c_hybrid.py --mode tunnel --n 18 --depth 11 "
                        f"--input-file target_N18L78D11.txt --window-size 5 --time-limit 140000 --seed {sd}"),
                    "pk_freed_n18_tunnel", "pk_n18_tunnel", 404,
                )

        time.sleep(POLL_SEC)

    log(f"done: reached deadline {DEADLINE.isoformat()}, stopping.")


if __name__ == "__main__":
    main()
