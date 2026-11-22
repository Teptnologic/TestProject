# 2v2 composition study — scripted bot v1

**Question:** in a 2v2, which pair of roles (support, marksman, mage, fighter,
tank, assassin) wins most?

**Answer in this simulator, with this bot:** two tanks. Tank + Tank beats all
20 other role pairs, and the counter-pick-proof strategy is to always pick it.
The best single team is **Sion + Ornn**, which beats all 54 other teams.

This is a result about the simulator and its scripted bot, not about real
League of Legends. Read the limits below before quoting it.

## Setup

- **Champions:** Garen (fighter), Ashe (marksman), Annie (mage), Nami,
  Nautilus, Thresh (support), Sion, Ornn (tank), Talon, Sylas (assassin).
  That gives 55 possible teams of two, duplicates allowed.
- **Match:** level 6, 3,000 gold, each unit buys its pack build, last team
  standing, 120 s timeout, open 3000 × 2000 map.
- **Bot:** the scripted bot as of commit `35f2f4f`, now `policy: scripted_basic`. It picks the nearest
  enemy, uses the first ability in its rule list whose condition holds,
  otherwise attacks; marksmen and mages back off between attacks. It never
  retreats, never focuses a target and never dodges.
- **Games:** every team against every team, 200 games with each team on
  each side: 3,025 pairings, 605,000 games. Draws count as half a win.
- **Role pairs:** a role pair's score averages all champion teams with
  those roles, each weighted equally.
- **Counter-pick-proof mix:** the Nash equilibrium of the symmetric game,
  found by fictitious play. "Best reply against it: 50%" means no pick does
  better than a coin flip against it.

Reproduce from the repository root:

```bash
cargo build --release
python3 tools/roundrobin/roundrobin.py run --runs 200 --bot scripted_basic --out docs/results/2v2_scripted_v1.json
python3 tools/roundrobin/roundrobin.py report docs/results/2v2_scripted_v1.json
```

## Results

Map-side check, 55 mirror matchups: blue 5477, red 5304, draws 219.

### Role pairs

| Rank | Role pair | Avg win rate vs the other 20 | Beats | Worst matchup |
|---|---|---|---|---|
| 1 | Tank + Tank | 92.4% | 20 / 20 | 64% vs Mage + Tank |
| 2 | Assassin + Tank | 83.1% | 19 / 20 | 28% vs Tank + Tank |
| 3 | Mage + Tank | 81.8% | 17 / 20 | 36% vs Tank + Tank |
| 4 | Support + Tank | 79.0% | 18 / 20 | 25% vs Tank + Tank |
| 5 | Marksman + Tank | 75.0% | 16 / 20 | 6% vs Tank + Tank |
| 6 | Assassin + Assassin | 71.2% | 15 / 20 | 18% vs Tank + Tank |
| 7 | Assassin + Support | 63.2% | 13 / 20 | 12% vs Tank + Tank |
| 8 | Fighter + Tank | 62.6% | 13 / 20 | 4% vs Tank + Tank |
| 9 | Assassin + Fighter | 59.2% | 13 / 20 | 5% vs Tank + Tank |
| 10 | Support + Support | 48.4% | 10 / 20 | 4% vs Tank + Tank |
| 11 | Mage + Support | 47.9% | 9 / 20 | 6% vs Tank + Tank |
| 12 | Assassin + Mage | 45.1% | 10 / 20 | 4% vs Tank + Tank |
| 13 | Assassin + Marksman | 44.2% | 8 / 20 | 0% vs Tank + Tank |
| 14 | Marksman + Support | 39.8% | 6 / 20 | 1% vs Tank + Tank |
| 15 | Fighter + Support | 35.7% | 5 / 20 | 1% vs Tank + Tank |
| 16 | Fighter + Marksman | 26.7% | 4 / 20 | 0% vs Marksman + Tank |
| 17 | Mage + Marksman | 24.8% | 4 / 20 | 0% vs Assassin + Tank |
| 18 | Mage + Mage | 23.3% | 3 / 20 | 1% vs Assassin + Assassin |
| 19 | Fighter + Mage | 16.8% | 3 / 20 | 0% vs Marksman + Tank |
| 20 | Fighter + Fighter | 16.7% | 2 / 20 | 0% vs Marksman + Tank |
| 21 | Marksman + Marksman | 13.1% | 2 / 20 | 0% vs Assassin + Tank |

Counter-pick-proof mix of role pairs: Tank + Tank 100% (best reply against it: 50.0%).

### Champion teams (top 12)

| Rank | Team | Roles | Avg win rate vs the other 54 | Worst matchup |
|---|---|---|---|---|
| 1 | Sion + Ornn | Tank + Tank | 93.7% | 63% vs Nautilus + Sylas |
| 2 | Sion + Sion | Tank + Tank | 89.8% | 15% vs Sion + Ornn |
| 3 | Nami + Sion | Support + Tank | 89.1% | 20% vs Sion + Ornn |
| 4 | Sion + Talon | Assassin + Tank | 88.0% | 17% vs Sion + Ornn |
| 5 | Nautilus + Sion | Support + Tank | 82.7% | 21% vs Sion + Sylas |
| 6 | Annie + Sion | Mage + Tank | 82.2% | 9% vs Sion + Ornn |
| 7 | Nami + Ornn | Support + Tank | 80.8% | 15% vs Nautilus + Sion |
| 8 | Ornn + Ornn | Tank + Tank | 80.5% | 13% vs Annie + Sion |
| 9 | Sion + Sylas | Assassin + Tank | 80.1% | 18% vs Sion + Talon |
| 10 | Ashe + Sion | Marksman + Tank | 74.0% | 0% vs Sion + Ornn |
| 11 | Ornn + Talon | Assassin + Tank | 73.3% | 6% vs Sion + Ornn |
| 12 | Ornn + Sylas | Assassin + Tank | 68.7% | 9% vs Sion + Talon |

Counter-pick-proof mix of champion teams: Sion + Ornn 100% (best reply against it: 50.0%).

### Champions

| Champion | Role | Avg win rate of teams that include them |
|---|---|---|
| Sion | Tank | 79.7% |
| Ornn | Tank | 68.1% |
| Talon | Assassin | 59.0% |
| Sylas | Assassin | 54.7% |
| Nautilus | Support | 54.5% |
| Nami | Support | 52.3% |
| Annie | Mage | 37.6% |
| Garen | Fighter | 34.9% |
| Thresh | Support | 32.9% |
| Ashe | Marksman | 32.2% |

## Limits

- **The bot decides a lot.** Fights are slugfests: nobody backs off, picks
  targets on purpose or dodges. That favours anything that soaks damage and
  chains crowd control. Better play could change the ranking.
- **Unverified numbers.** Many ability values for the seven newer champions
  were filled in from memory and are tagged `# unverified` in
  `content/lol/authored/units/`. Sion is on nine of the top ten teams, so
  his numbers matter most.
- **Simplified kits.** Each unit file lists what is left out (for example
  Sylas has no R, Sion does not revive, Talon has no stealth or wall hop).
- **No map.** No terrain, vision or levelling; one fixed level and budget.
- **Map side.** Blue wins slightly more in mirror matches (about 51%).
  Every pairing is played from both sides, so this cancels out.

Raw results: [`2v2_scripted_v1.json`](2v2_scripted_v1.json).
