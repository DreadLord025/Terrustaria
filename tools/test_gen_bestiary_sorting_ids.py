#!/usr/bin/env python3
"""gen_bestiary_sorting_ids checks — A10-0043 / A10-0085.

Run:  python tools/test_gen_bestiary_sorting_ids.py   (exit 0 = all pass)
"""
import runpy
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def load():
    argv = sys.argv
    sys.argv = ["gen_bestiary_sorting_ids.py", "--check"]
    try:
        return runpy.run_path(str(ROOT / "tools" / "gen_bestiary_sorting_ids.py"))
    finally:
        sys.argv = argv


def a10_0043_negated_classic_flag(g):
    # NPC.cs:9958-9966 (type 85) / :17143-17151 (type 629): `if (!Main.hardMode)`
    # runs in the fresh Classic sample (`Main.hardMode == false`).
    rowmap = {net: key for key, net in g["rows"]}
    for t in (85, 629):
        st = g["set_defaults_positive"](t)
        assert st["rarity"] == 4, (t, st["rarity"])
        assert (st["damage"], st["defense"], st["lifeMax"], st["value"]) == (30, 12, 300, 20000.0), (t, st)
        power = st["damage"] + st["defense"] + st["lifeMax"] // 4
        assert power == 117 and rowmap[t][7] == 117, (t, power, rowmap[t][7])


def a10_0085_stars_by_npc_type(g):
    # ContentSamples.cs:813-816: NpcBestiaryRarityStars[npc.type]; for net < 0
    # `npc.type` is the positive base type (NPCID.NetIdMap).
    netidmap, overrides, sf = g["NETIDMAP"], g["overrides"], g["stars_formula"]
    sdp, stars, is_critter = g["set_defaults_positive"], g["stars"], g["is_critter"]
    rowmap = {net: key for key, net in g["rows"]}
    want = {
        -65: 1, -63: 1, -60: 2, -59: 1, -57: 1, -55: 2, -54: 2,
        -53: 1, -17: 1, -13: 2, -9: 1, -4: 1,
    }
    for net in range(-65, 0):
        t = netidmap[-net - 1]
        st_pos = sdp(t)
        expected = overrides.get(t, sf(st_pos))
        got = stars(t, st_pos)
        assert got == expected, (net, t, got, expected)
        if net in want:
            assert got == want[net], (net, t, got, want[net])
        if net in rowmap:
            assert rowmap[net][8] == expected, (net, t, rowmap[net][8], expected)
    assert not is_critter({"lifeMax": 5, "damage": 0}, 594)
    assert not is_critter({"lifeMax": 5, "damage": 0}, 686)
    assert is_critter({"lifeMax": 5, "damage": 0}, 1)


def main():
    g = load()
    a10_0043_negated_classic_flag(g)
    a10_0085_stars_by_npc_type(g)
    print("test_gen_bestiary_sorting_ids: OK")


if __name__ == "__main__":
    main()
