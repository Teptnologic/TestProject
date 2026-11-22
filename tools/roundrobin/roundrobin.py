#!/usr/bin/env python3
"""2v2 round-robin: every team of two champions against every other team.

Run from the repository root after `cargo build --release`:

    python3 tools/roundrobin/roundrobin.py run --runs 200 --out docs/results/2v2.json
    python3 tools/roundrobin/roundrobin.py report docs/results/2v2.json

`run` writes one scenario per ordered pair of teams (blue vs red), plays it
with `arena batch`, and stores wins, losses and draws per pair. Every pair
is played from both sides, so map-side advantage cancels out when pooled.

`report` pools both sides, groups champion teams into role pairs (each
champion team of a role pair weighted equally), ranks them, and solves for
the counter-pick-proof mix (the Nash equilibrium of the symmetric zero-sum
game, by fictitious play). Draws count as half a win.
"""

import argparse
import itertools
import json
import os
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

ROLES = {
    "garen": "Fighter",
    "ashe": "Marksman",
    "annie": "Mage",
    "nami": "Support",
    "nautilus": "Support",
    "thresh": "Support",
    "sion": "Tank",
    "ornn": "Tank",
    "talon": "Assassin",
    "sylas": "Assassin",
}

SCENARIO = """name: {name}
pack: {pack}
map: {{ width: 3000, height: 2000 }}
timeout_s: 120
spawn_jitter: 200
mode: {{ type: elimination }}
teams:
{teams}"""


def scenario(blue, red, pack, policy="scripted"):
    def team(name, comp, x):
        members = "\n".join(
            f"      - {{ unit: {u}, level: 6, gold: 3000, spawn: [{x}, {y}], loadout: policy, policy: {policy} }}"
            for u, y in zip(comp, (900, 1100))
        )
        return f"  - name: {name}\n    members:\n{members}\n"

    return SCENARIO.format(
        name=f"{'+'.join(blue)} vs {'+'.join(red)}",
        pack=pack,
        teams=team("blue", blue, 1000) + team("red", red, 2000),
    )


def teams_of(champions):
    return ["+".join(t) for t in itertools.combinations_with_replacement(champions, 2)]


def run(args):
    root = os.getcwd()
    arena = os.path.join(root, "target", "release", "arena")
    pack = os.path.join(root, "content", "lol")
    champions = args.champions.split(",") if args.champions else list(ROLES)
    teams = [t.split("+") for t in teams_of(champions)]
    jobs = list(enumerate(itertools.product(teams, teams)))
    tmp = tempfile.mkdtemp(prefix="roundrobin-")

    def play(job):
        i, (blue, red) = job
        path = os.path.join(tmp, f"{i}.yaml")
        with open(path, "w") as f:
            f.write(scenario(blue, red, pack, args.bot))
        out = subprocess.run(
            [arena, "batch", path, "--runs", str(args.runs), "--seed", str(1 + i * args.runs), "--json"],
            capture_output=True, text=True, check=True,
        ).stdout
        os.remove(path)
        d = json.loads(out)
        key = f"{'+'.join(blue)}|{'+'.join(red)}"
        return key, {"bw": d["teams"]["blue"]["wins"], "rw": d["teams"]["red"]["wins"], "dr": d["draws"]}

    started = time.time()
    results = {}
    with ThreadPoolExecutor(args.jobs) as pool:
        for n, (key, value) in enumerate(pool.map(play, jobs), 1):
            results[key] = value
            if n % 500 == 0 or n == len(jobs):
                print(f"{n}/{len(jobs)} pairings, {time.time() - started:.0f} s", file=sys.stderr)
    os.rmdir(tmp)
    meta = {"champions": champions, "runs_per_side": args.runs, "roles": {c: ROLES[c] for c in champions}, "bot": args.bot}
    with open(args.out, "w") as f:
        json.dump({"meta": meta, "results": results}, f, separators=(",", ":"))
    print(f"wrote {args.out}", file=sys.stderr)


def nash(keys, M, iters=300000):
    """Fictitious play on the symmetric zero-sum game M[a][b] - 0.5."""
    n = len(keys)
    A = [[M[keys[i]][keys[j]] - 0.5 for j in range(n)] for i in range(n)]
    counts = [0] * n
    counts[0] = 1
    payoff = [A[i][0] for i in range(n)]
    for _ in range(iters):
        k = max(range(n), key=lambda i: payoff[i])
        counts[k] += 1
        for i in range(n):
            payoff[i] += A[i][k]
    total = sum(counts)
    mix = [c / total for c in counts]
    best_reply = max(sum(A[i][j] * mix[j] for j in range(n)) for i in range(n)) + 0.5
    return mix, best_reply


def report(args):
    with open(args.results) as f:
        data = json.load(f)
    r, roles = data["results"], data["meta"]["roles"]
    teams = teams_of(data["meta"]["champions"])

    def pooled(a, b):
        x, y = r[f"{a}|{b}"], r[f"{b}|{a}"]
        return x["bw"] + y["rw"], x["rw"] + y["bw"], x["dr"] + y["dr"]

    P = {}
    for a in teams:
        P[a] = {}
        for b in teams:
            w, l, d = pooled(a, b)
            P[a][b] = (w + d / 2) / (w + l + d)

    def rolepair(t):
        return " + ".join(sorted(roles[c] for c in t.split("+")))

    pairs = sorted({rolepair(t) for t in teams})
    members = {p: [t for t in teams if rolepair(t) == p] for p in pairs}
    R = {
        a: {b: sum(P[x][y] for x in members[a] for y in members[b]) / (len(members[a]) * len(members[b])) for b in pairs}
        for a in pairs
    }
    pretty = lambda t: " + ".join(c.capitalize() for c in t.split("+"))

    mirrors = [r[f"{t}|{t}"] for t in teams]
    bw, rw, dr = (sum(m[k] for m in mirrors) for k in ("bw", "rw", "dr"))
    print(f"Map-side check, {len(teams)} mirror matchups: blue {bw}, red {rw}, draws {dr}.\n")

    print("### Role pairs\n")
    print(f"| Rank | Role pair | Avg win rate vs the other {len(pairs) - 1} | Beats | Worst matchup |")
    print("|---|---|---|---|---|")
    ranked = sorted(pairs, key=lambda a: -sum(R[a][b] for b in pairs if b != a))
    for i, a in enumerate(ranked, 1):
        others = [b for b in pairs if b != a]
        avg = sum(R[a][b] for b in others) / len(others)
        worst = min(others, key=lambda b: R[a][b])
        beats = sum(R[a][b] > 0.5 for b in others)
        print(f"| {i} | {a} | {avg * 100:.1f}% | {beats} / {len(others)} | {R[a][worst] * 100:.0f}% vs {worst} |")
    mix, best = nash(pairs, R)
    shown = ", ".join(f"{k} {m * 100:.0f}%" for k, m in sorted(zip(pairs, mix), key=lambda z: -z[1]) if m > 0.01)
    print(f"\nCounter-pick-proof mix of role pairs: {shown} (best reply against it: {best * 100:.1f}%).\n")

    print("### Champion teams (top 12)\n")
    print(f"| Rank | Team | Roles | Avg win rate vs the other {len(teams) - 1} | Worst matchup |")
    print("|---|---|---|---|---|")
    ranked_t = sorted(teams, key=lambda a: -sum(P[a][b] for b in teams if b != a))
    for i, a in enumerate(ranked_t[:12], 1):
        others = [b for b in teams if b != a]
        avg = sum(P[a][b] for b in others) / len(others)
        worst = min(others, key=lambda b: P[a][b])
        print(f"| {i} | {pretty(a)} | {rolepair(a)} | {avg * 100:.1f}% | {P[a][worst] * 100:.0f}% vs {pretty(worst)} |")
    mix, best = nash(teams, P)
    shown = ", ".join(f"{pretty(k)} {m * 100:.0f}%" for k, m in sorted(zip(teams, mix), key=lambda z: -z[1]) if m > 0.01)
    print(f"\nCounter-pick-proof mix of champion teams: {shown} (best reply against it: {best * 100:.1f}%).\n")

    print("### Champions\n")
    print("| Champion | Role | Avg win rate of teams that include them |")
    print("|---|---|---|")
    strength = {}
    for c in data["meta"]["champions"]:
        ts = [a for a in teams if c in a.split("+")]
        strength[c] = sum(sum(P[a][b] for b in teams) / len(teams) for a in ts) / len(ts)
    for c in sorted(strength, key=lambda c: -strength[c]):
        print(f"| {c.capitalize()} | {roles[c]} | {strength[c] * 100:.1f}% |")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("run", help="play every team against every team")
    p.add_argument("--runs", type=int, default=200, help="games per ordered pairing (per side)")
    p.add_argument("--jobs", type=int, default=2, help="pairings played at once (each batch is itself parallel)")
    p.add_argument("--champions", help="comma-separated subset (default: all in ROLES)")
    p.add_argument("--bot", default="scripted", choices=["scripted", "scripted_basic"],
                   help="scripted: with focus fire, retreat, dodging, leading; scripted_basic: without")
    p.add_argument("--out", required=True)
    p.set_defaults(func=run)
    p = sub.add_parser("report", help="print the analysis as Markdown")
    p.add_argument("results")
    p.set_defaults(func=report)
    args = ap.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
