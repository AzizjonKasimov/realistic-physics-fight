"""Plays whole bouts and shows how they change round by round: how much
strength each fighter's arms have left, how fast its crosses land, how hard
its punches turn the other's head, and how often one rocks it. Use it to see
whether punches still hurt in the last round, and what a setting of the
engine does to that.

    python tools/rounds.py [--set NAME=VALUE[,NAME=VALUE...]]... [--players boxer,presser]
        [--levels normal,hard] [--seeds 1,2] [--rounds 3] [--round 60] [--at-once 8]
        [--exe FILE] [--classic]

Each `--set` is one row of the comparison, played beside the way things are
(leave it out for the way things are alone). The engine's movement AI moves
the fighters unless `--classic` says otherwise. Each bout is played by the
bout trial in a process of its own (`src/trial.rs`, `print_bouts` with
`RP_TRACE_BOUT=1`), which `--exe` names when it is built already (`cargo test
--release --no-run`). It writes nothing to the project.
"""
import argparse
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

STAGE = re.compile(r"^ *([\d.]+)s (round|count r|rest|over|free) ?(\d*):.* tired P ([\d.]+) O ([\d.]+);")
TURNED = re.compile(r"^turned ([\d.]+) ([PO]) ([\d.]+) rad/s, rocked (\d+) times")
LANDING = re.compile(r"^landing ([\d.]+) ([PO]) (cross|jab) on (\w+) ([\d.]+) m/s")
RESULT = re.compile(r"^(?:easy|normal|hard|dummy) +[a-z]+ +\d+ .*?(Some\(.*?\)|None)(  FELL)?  tired")


def built(folder):
    """The bout trial's program, built first if need be."""
    done = subprocess.run(
        ["cargo", "test", "--release", "--no-run"], cwd=folder, capture_output=True, text=True, encoding="utf-8"
    )
    found = re.search(r"Executable unittests .*\((.+?\.exe|.+?)\)", done.stderr)
    if done.returncode or not found:
        sys.exit(done.stderr[-3000:])
    return os.path.join(folder, found.group(1))


def play(exe, folder, settings, player, level, seed, rounds, seconds):
    """One bout's trace."""
    env = dict(
        os.environ, RP_PLAYER=player, RP_LEVEL=level, RP_SEED=str(seed), RP_BOUTS=str(seed),
        RP_ROUNDS=str(rounds), RP_ROUND=str(seconds), RP_TRACE_BOUT="1", RP_SET=",".join(settings),
    )
    done = subprocess.run(
        [exe, "print_bouts", "--ignored", "--nocapture"], cwd=folder, env=env, capture_output=True, text=True,
        encoding="utf-8", errors="replace",
    )
    if done.returncode:
        sys.exit(f"{player} {level} {seed} {settings}: {done.stdout[-2000:]}{done.stderr[-2000:]}")
    return done.stdout


def read(text):
    """What a trace says of each round: both fighters' tiredness as it began
    and ended, the landings and the head turns in it, and the bout's end."""
    rounds, now, outcome, rocked = {}, None, "", {"P": 0, "O": 0}
    for line in text.splitlines():
        if m := STAGE.match(line):
            clock, stage, number, *tired = m.groups()
            if stage in ("round", "count r"):
                now = rounds.setdefault(int(number), {"tired": [], "land": [], "turn": [], "rocks": [], "counts": 0, "was": ""})
                now["tired"].append([float(t) for t in tired])
                now["counts"] += stage == "count r" and now["was"] != stage
                now["was"] = stage
                now["seconds"] = now.get("seconds", 0) + 0.5
        elif now is not None and (m := TURNED.match(line)):
            who, turn, times = m.group(2), float(m.group(3)), int(m.group(4))
            now["turn"].append((who, turn))
            if times > rocked[who]:
                now["rocks"].append(who)
                rocked[who] = times
        elif now is not None and (m := LANDING.match(line)):
            now["land"].append((m.group(2), m.group(3), m.group(4), float(m.group(5))))
        elif m := RESULT.match(line):
            outcome = m.group(1).replace("Some(", "", 1)[:-1] if m.group(1) != "None" else "none"
    return rounds, outcome


def mean(values, form="{:.1f}"):
    values = list(values)
    return form.format(sum(values) / len(values)) if values else "-"


def show(name, bouts, rounds):
    print(f"\n{name}: {len(bouts)} bouts")
    print("  round  arms % P began/ended  arms % O began/ended  cross m/s P/O  head turned rad/s, P's punches/O's  hard turns (10+) P/O  rocks by P/O  counts  bouts")
    for number in range(1, rounds + 1):
        got = [r[number] for r, _ in bouts if number in r]
        if not got:
            continue
        arms = lambda at, side: mean((100 * (1 - g["tired"][at][side]) for g in got), "{:.0f}")
        cross = lambda who: mean(s for g in got for w, kind, on, s in g["land"] if w == who and kind == "cross" and on == "Head")
        # A fighter's punches turn the other's head.
        turns = lambda who: [t for g in got for w, t in g["turn"] if w != who]
        rocks = lambda who: sum(w != who for g in got for w in g["rocks"])
        print(
            f"  {number:5d}  {arms(0, 0):>9} / {arms(-1, 0):<9}  {arms(0, 1):>9} / {arms(-1, 1):<9}"
            f"  {cross('P'):>5} / {cross('O'):<5}  {mean(turns('P')):>15} / {mean(turns('O')):<15}"
            f"  {sum(t >= 10 for t in turns('P')):>9} / {sum(t >= 10 for t in turns('O')):<9}"
            f"  {rocks('P'):>5} / {rocks('O'):<4}  {sum(g['counts'] for g in got):>5}  {len(got):>5}"
        )
    print("  ends: " + "; ".join(sorted(outcome for _, outcome in bouts)))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--set", action="append", default=[], dest="sets")
    parser.add_argument("--players", default="boxer,presser")
    parser.add_argument("--levels", default="normal,hard")
    parser.add_argument("--seeds", default="1,2")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--round", type=float, default=60.0)
    parser.add_argument("--at-once", type=int, default=8)
    parser.add_argument("--exe")
    parser.add_argument("--classic", action="store_true")
    parser.add_argument("--by-player", action="store_true", help="a table for each player")
    parser.add_argument("--no-base", action="store_true", help="leave out the way things are")
    args = parser.parse_args()
    folder = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    exe = args.exe or built(folder)
    moved = [] if args.classic else ["fighters_by_ai=true"]
    ways = ([] if args.no_base and args.sets else [("as it is", moved)]) + [(s, moved + s.split(",")) for s in args.sets]
    jobs = [
        (way, player, level, int(seed))
        for way, _ in ways
        for player in args.players.split(",")
        for level in args.levels.split(",")
        for seed in args.seeds.split(",")
    ]
    started = time.time()
    with ThreadPoolExecutor(args.at_once) as pool:
        settings = dict(ways)
        traces = list(pool.map(lambda j: play(exe, folder, settings[j[0]], *j[1:], args.rounds, args.round), jobs))
    bouts = {job: read(trace) for job, trace in zip(jobs, traces)}
    for way, _ in ways:
        for player in args.players.split(",") if args.by_player else [None]:
            these = [b for (w, p, *_), b in bouts.items() if w == way and player in (None, p)]
            show(way + (f", {player}" if player else ""), these, args.rounds)
    print(f"\n{len(jobs)} bouts in {time.time() - started:.0f} s")


if __name__ == "__main__":
    main()
