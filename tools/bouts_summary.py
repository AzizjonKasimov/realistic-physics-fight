"""Sums the bout trial's table up by level: how many punches each level's
opponent lands on a scripted player, bout against bout, and how sure the
levels' order is. Use it to tell whether a change (a new engine, a new
opponent) moved how hard the levels are, and whether a test that plays a few
fixed bouts would still pass on other bouts.

Save the trial's table and give it here, one file for each build to compare:

    RP_BOUTS=48 RP_ROUND=15 RP_PLAYER=boxer cargo test --release print_bouts -- --ignored --nocapture > bouts.txt
    python tools/bouts_summary.py bouts.txt [OTHER.txt ...] [--bouts 12] [--counted]

For each scripted player in a file it prints what each level's opponent and
the player land a bout, how many more the hard opponent lands than the easy
one on the same seed (with its standard error), what each block of `--bouts`
seeds adds up to (12, as the test `a_careful_player_beats_easy_and_hard_hits_it_harder`
plays), and how often that many bouts would fall short of a lead of 0, half a
punch a bout, and a punch a bout. `--counted` compares the punches that
counted for the score instead of the clean ones. It only reads the files.
"""
import argparse
import math
import re

ROW = re.compile(
    r"^(easy|normal|hard) +([a-z]+) +(\d+) +(\d+)/(\d+) +(\d+)/(\d+) +(\d+)/(\d+)"
)
LEVELS = ("easy", "normal", "hard")


def mean(values):
    return sum(values) / len(values)


def spread(values):
    """The sample standard deviation, or 0 for a single value."""
    if len(values) < 2:
        return 0.0
    m = mean(values)
    return math.sqrt(sum((v - m) ** 2 for v in values) / (len(values) - 1))


def read_rows(path, counted):
    """Each bout's punches by (player, level, seed): the player's and the
    opponent's clean (or counted) punches, and whether a fighter fell."""
    mine, theirs = (8, 9) if counted else (6, 7)
    rows = {}
    with open(path, encoding="utf-8", errors="replace") as lines:
        for line in lines:
            m = ROW.match(line)
            if m:
                rows[(m.group(2), m.group(1), int(m.group(3)))] = {
                    "player": int(m.group(mine)),
                    "opponent": int(m.group(theirs)),
                    "fell": "FELL" in line,
                }
    return rows


def sum_up(player, rows, block, kind):
    seeds = sorted({seed for (who, _, seed) in rows if who == player})
    print(f"  player {player}, {len(seeds)} seeds:")
    for level in LEVELS:
        got = [rows[(player, level, s)] for s in seeds if (player, level, s) in rows]
        if not got:
            continue
        theirs = [g["opponent"] for g in got]
        mine = [g["player"] for g in got]
        print(
            f"    {level:6s} opponent lands {mean(theirs):.2f} {kind} a bout (sd {spread(theirs):.2f}), "
            f"the player {mean(mine):.2f}; bouts with a fall {sum(g['fell'] for g in got)} of {len(got)}"
        )
    both = [s for s in seeds if (player, "easy", s) in rows and (player, "hard", s) in rows]
    if not both:
        return

    def landed(level, seed, side="opponent"):
        return rows[(player, level, seed)][side]

    lead = [landed("hard", s) - landed("easy", s) for s in both]
    d, sd = mean(lead), spread(lead)
    print(
        f"    hard less easy, bout against bout: {d:+.2f} a bout (sd {sd:.2f}, "
        f"standard error {sd / math.sqrt(len(lead)):.2f}); hard more in {sum(x > 0 for x in lead)}, "
        f"fewer in {sum(x < 0 for x in lead)}, the same in {sum(x == 0 for x in lead)}"
    )
    ahead = [landed("easy", s, "player") - landed("easy", s) for s in both]
    print(
        f"    the player less the easy opponent: {mean(ahead):+.2f} a bout (sd {spread(ahead):.2f}); "
        f"the player ahead in {sum(x > 0 for x in ahead)} of {len(ahead)}"
    )
    # What a test of `block` bouts would see: each run of that many seeds.
    for start in range(0, len(both) - block + 1, block):
        run = both[start : start + block]
        hard = sum(landed("hard", s) for s in run)
        easy = sum(landed("easy", s) for s in run)
        more = sum(landed("hard", s) > landed("easy", s) for s in run)
        print(
            f"      seeds {run[0]:2d}-{run[-1]:2d}: hard {hard}, easy {easy} (hard {hard - easy:+d}, "
            f"more in {more} of {block}); the player on easy {sum(landed('easy', s, 'player') for s in run)}"
        )
    # How often that many bouts like these would fall short of a lead, taking
    # their sum as normally spread: a rough figure, good to tell 1% from 20%.
    if sd > 0:
        for bar in (0, block // 2, block):
            z = (block * d - bar) / (sd * math.sqrt(block))
            short = 0.5 * math.erfc(z / math.sqrt(2))
            print(
                f"      {block} bouts fall short of hard >= easy + {bar:2d} about {short * 100:.1f}% of the time"
            )


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("files", nargs="+", help="saved output of the bout trial (print_bouts)")
    parser.add_argument("--bouts", type=int, default=12, help="how many bouts a test plays (12)")
    parser.add_argument("--counted", action="store_true", help="compare counted punches, not clean ones")
    args = parser.parse_args()
    kind = "counted" if args.counted else "clean"
    for path in args.files:
        rows = read_rows(path, args.counted)
        print(f"== {path.replace(chr(92), '/').split('/')[-1]}")
        if not rows:
            print("  no rows of the bout trial's table found")
            continue
        players = []
        for who, _, _ in rows:
            if who not in players:
                players.append(who)
        for player in players:
            sum_up(player, rows, max(args.bouts, 1), kind)


if __name__ == "__main__":
    main()
