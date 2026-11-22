# 2v2 composition study — scripted bot v2

Same question and setup as [v1](2v2_scripted_v1.md), rerun after upgrading
the scripted bot with four tactics.

**Answer in this simulator, with this bot:**

- **Picking roles only:** still **Tank + Tank**. It beats all 20 other role
  pairs and is still the counter-pick-proof choice, but by a smaller margin
  than before (86% average, down from 92%; its closest matchup is now 54%).
- **Picking champions:** **Sion plus an assassin.** The counter-pick-proof
  mix is Sion + Sylas 71%, Sion + Talon 19%, Sion + Sion 10%. No single team
  is unbeatable any more: each top team loses at least one matchup.
- **Sion is the constant.** Teams with Sion win 82.5% on average, more than
  before (80%), and he is on the top eight teams. Ornn fell from 68% to 60%.

The two answers differ because a role pair's score averages over its
champions: Tank + Tank includes Ornn + Ornn, while "Assassin + Tank" pays
for weak combinations such as Ornn + Talon.

This is a result about the simulator and its scripted bot, not about real
League of Legends. See [Limits](#limits).

## What changed in the bot

The bot as of this commit (`PolicyConfig::Scripted`, the default) adds four
tactics to v1, each measured on sample matches before the full run:

| Tactic | What it does | Measured effect (v1 → v2) |
|---|---|---|
| Focus fire | The team attacks the same enemy: lowest health first, then closest to the team | Share of a team's damage on one enemy before the first kill: 61% → 74% |
| Retreat | Below 25% health and losing the trade, back off towards the healthiest ally; still uses shields and heals | Below 25% health, moving away from the nearest enemy: 12% → 52% of the time |
| Dodging | Steps out of straight skillshots and point-targeted areas, reacting to the cast wind-up; may cancel its own basic-attack wind-up to do so; ignores anything landing within 0.2 s | Thresh Q hits 100% → 60%, Ashe R 100% → 67%, Ashe W 93% → 73% |
| Leading | Aims point-targeted abilities where the enemy will be, from its observed velocity and the ability's cast time and missile speed | Part of the hit rates above |

The v1 bot is still available as `policy: scripted_basic`.

Some skillshots stay near-certain: Nautilus Q (90%) and Sion Q (96%). Both
are fast or very wide here; Sion Q is a 300-radius circle centred on the
aim point, an unverified simplification of its real rectangle.

## Rank changes, role pairs

| Role pair | v1 rank (avg) | v2 rank (avg) | Change (points) |
|---|---|---|---|
| Tank + Tank | 1 (92%) | 1 (86%) | -6 |
| Assassin + Tank | 2 (83%) | 2 (83%) | -1 |
| Mage + Tank | 3 (82%) | 3 (79%) | -3 |
| Assassin + Assassin | 6 (71%) | 4 (73%) | +2 |
| Support + Tank | 4 (79%) | 5 (71%) | -8 |
| Marksman + Tank | 5 (75%) | 6 (71%) | -4 |
| Fighter + Tank | 8 (63%) | 7 (62%) | -0 |
| Assassin + Mage | 12 (45%) | 8 (62%) | +17 |
| Assassin + Support | 7 (63%) | 9 (57%) | -6 |
| Assassin + Fighter | 9 (59%) | 10 (54%) | -5 |
| Mage + Support | 11 (48%) | 11 (49%) | +1 |
| Support + Support | 10 (48%) | 12 (41%) | -7 |
| Assassin + Marksman | 13 (44%) | 13 (40%) | -4 |
| Mage + Mage | 18 (23%) | 14 (39%) | +16 |
| Fighter + Mage | 19 (17%) | 15 (34%) | +17 |
| Marksman + Support | 14 (40%) | 16 (34%) | -6 |
| Fighter + Support | 15 (36%) | 17 (32%) | -3 |
| Mage + Marksman | 17 (25%) | 18 (25%) | +0 |
| Fighter + Fighter | 20 (17%) | 19 (24%) | +8 |
| Fighter + Marksman | 16 (27%) | 20 (20%) | -7 |
| Marksman + Marksman | 21 (13%) | 21 (12%) | -1 |

The biggest gains went to mages (Assassin + Mage +17, Mage + Mage +16,
Fighter + Mage +17): focus fire and leading suit burst. Supports and
marksmen lost ground: dodging hurts skillshot supports such as Thresh, and
focus fire punishes fragile carries.

## Setup

As in v1: 10 champions, 55 teams, level 6, 3,000 gold, last team standing,
120 s timeout, open 3000 × 2000 map, 200 games per side per pairing
(605,000 games), draws count as half.

```bash
cargo build --release
python3 tools/roundrobin/roundrobin.py run --runs 200 --bot scripted --out docs/results/2v2_scripted_v2.json
python3 tools/roundrobin/roundrobin.py report docs/results/2v2_scripted_v2.json
```

## Results

Map-side check, 55 mirror matchups: blue 5494, red 5424, draws 82.

### Role pairs

| Rank | Role pair | Avg win rate vs the other 20 | Beats | Worst matchup |
|---|---|---|---|---|
| 1 | Tank + Tank | 86.1% | 20 / 20 | 54% vs Assassin + Tank |
| 2 | Assassin + Tank | 82.6% | 19 / 20 | 46% vs Tank + Tank |
| 3 | Mage + Tank | 79.2% | 18 / 20 | 37% vs Tank + Tank |
| 4 | Assassin + Assassin | 73.0% | 17 / 20 | 31% vs Assassin + Tank |
| 5 | Support + Tank | 71.3% | 16 / 20 | 25% vs Tank + Tank |
| 6 | Marksman + Tank | 71.0% | 15 / 20 | 19% vs Tank + Tank |
| 7 | Fighter + Tank | 62.3% | 13 / 20 | 16% vs Tank + Tank |
| 8 | Assassin + Mage | 62.1% | 13 / 20 | 19% vs Tank + Tank |
| 9 | Assassin + Support | 57.1% | 12 / 20 | 11% vs Tank + Tank |
| 10 | Assassin + Fighter | 54.4% | 12 / 20 | 13% vs Tank + Tank |
| 11 | Mage + Support | 49.1% | 9 / 20 | 11% vs Tank + Tank |
| 12 | Support + Support | 41.0% | 7 / 20 | 10% vs Tank + Tank |
| 13 | Assassin + Marksman | 40.1% | 9 / 20 | 2% vs Tank + Tank |
| 14 | Mage + Mage | 38.9% | 8 / 20 | 2% vs Assassin + Assassin |
| 15 | Fighter + Mage | 34.0% | 4 / 20 | 4% vs Mage + Tank |
| 16 | Marksman + Support | 33.5% | 5 / 20 | 4% vs Assassin + Assassin |
| 17 | Fighter + Support | 32.5% | 4 / 20 | 4% vs Tank + Tank |
| 18 | Mage + Marksman | 25.2% | 4 / 20 | 0% vs Assassin + Assassin |
| 19 | Fighter + Fighter | 24.4% | 3 / 20 | 0% vs Mage + Tank |
| 20 | Fighter + Marksman | 19.9% | 2 / 20 | 0% vs Tank + Tank |
| 21 | Marksman + Marksman | 12.2% | 0 / 20 | 0% vs Assassin + Assassin |

Counter-pick-proof mix of role pairs: Tank + Tank 100% (best reply against it: 50.0%).

### Champion teams (top 12)

| Rank | Team | Roles | Avg win rate vs the other 54 | Worst matchup |
|---|---|---|---|---|
| 1 | Sion + Sion | Tank + Tank | 91.4% | 34% vs Sion + Ornn |
| 2 | Sion + Talon | Assassin + Tank | 90.8% | 37% vs Sion + Sion |
| 3 | Sion + Sylas | Assassin + Tank | 90.5% | 48% vs Sion + Talon |
| 4 | Nami + Sion | Support + Tank | 89.8% | 39% vs Sion + Sylas |
| 5 | Sion + Ornn | Tank + Tank | 89.8% | 31% vs Sion + Sylas |
| 6 | Annie + Sion | Mage + Tank | 88.0% | 37% vs Sion + Sylas |
| 7 | Ashe + Sion | Marksman + Tank | 80.1% | 7% vs Sion + Ornn |
| 8 | Nautilus + Sion | Support + Tank | 79.3% | 21% vs Sion + Sylas |
| 9 | Sylas + Sylas | Assassin + Assassin | 73.0% | 2% vs Sion + Talon |
| 10 | Garen + Sion | Fighter + Tank | 71.0% | 3% vs Sion + Sion |
| 11 | Nami + Ornn | Support + Tank | 69.5% | 10% vs Annie + Sion |
| 12 | Talon + Sylas | Assassin + Assassin | 68.0% | 3% vs Sion + Sion |

Counter-pick-proof mix of champion teams: Sion + Sylas 71%, Sion + Talon 19%, Sion + Sion 10% (best reply against it: 50.0%).

### Champions

| Champion | Role | Avg win rate of teams that include them |
|---|---|---|
| Sion | Tank | 82.5% |
| Ornn | Tank | 60.2% |
| Sylas | Assassin | 58.6% |
| Talon | Assassin | 56.7% |
| Nami | Support | 51.5% |
| Nautilus | Support | 51.0% |
| Annie | Mage | 46.2% |
| Garen | Fighter | 36.3% |
| Ashe | Marksman | 32.6% |
| Thresh | Support | 29.5% |

## Limits

- **Still a scripted bot.** It has no team plan beyond focus fire, no
  baiting, no saving crowd control for the right moment, and fixed
  thresholds. Trained agents (milestone M8) are the next step.
- **Unverified numbers.** Many values for the seven newer champions are
  tagged `# unverified`. Sion now carries the result even more, so checking
  his kit is the most important correction.
- **Simplified kits, no map, one level and budget** — as in v1.

Raw results: [`2v2_scripted_v2.json`](2v2_scripted_v2.json).
