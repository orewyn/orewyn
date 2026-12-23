# Learned anti-cheat

Status: design, accepted in [ADR 0470](../adr/0470-a-self-learning-anti-cheat.md). The rules and the prediction it builds on exist; nothing else of it is built. Phase 0 is being built first; the [open decisions](#open-decisions-for-the-owner) are the owner's. It extends the [anti-cheat](anticheat.md).

## Summary

This design adds a self-learning layer to the orewyn anti-cheat that answers one question the other layers cannot: did a human produce this stream of legal actions?

The predictive checks refuse a move that vanilla physics cannot produce. They are blind to cheats whose every action is legal: aim assistance, click automation, scaffold building, x-ray and bots. Those cheats differ from honest play only in their pattern over time, which is what a model can learn.

The owner set these requirements on 2026-12-23: the model learns and develops by itself from real live player data as it is; it identifies packet oddities, highly repeated behaviour and item duplication; it learns from known cheaters, as cheaters; it comes with real-user monitoring; and the whole anti-cheat, with the existing prediction kept, is one plugin. The design in seven points:

- **One plugin for the whole anti-cheat.** The login gate, the client checks, the movement checks with their prediction, and everything in this design are one SDK plugin with one ID. Each feature is a setting.
- **Three learners.** A population model learns normal play from everyone, with no labels, and a second population learns cheating from known cheaters. A per-player baseline notices a sudden change. A supervised model learns from the labels that live play produces by itself: exact checks, probes and staff verdicts.
- **Guarded self-learning.** Cheaters are in the live data. Trust weights, caps for each account, trimming, fixed anchor cases and a shadow period keep them from teaching the model that cheating is normal.
- **Oddities, repetition and duplication as families of their own.** The model learns the order a real client sends things in and flags clients that break it. It flags highly repeated behaviour: loops, exact repeats and scripts shared between accounts. It identifies item duplication from an item ledger and from the actions that come before a dupe.
- **Real-user monitoring.** One telemetry stream feeds both the model and staff tools: a live view and a timeline for each session, and health figures for the population.
- **Evidence, not single verdicts.** Each window of play gives a small score. Scores add up for each player and each family, across sessions, and decay with time.
- **The model raises suspicion and the rules convict.** The prediction keeps refusing impossible moves as it does today. Rising evidence tightens the exact checks for that player, runs targeted probes and alerts staff with reasons. A kick needs a second, independent source.

The main limit is stated plainly: a false kick rate of 1 in 100,000 player-hours takes about 300,000 verified hours to show. A cluster earns that only with time, so the model does not kick alone at first.

Seven decisions for the owner are at the end.

## Where the learned layer sits

The anti-cheat has three layers, and each asks a different question. The learned layer is the third, and it only handles what the first two cannot decide.

| Layer | Question | Catches | Blind to |
| --- | --- | --- | --- |
| Rules (exists) | Is this value allowed? | Pitch past 90 degrees, illegal flight flag, cheat client brands, login floods | Anything inside the limits |
| Prediction (exists, [ADR 0460](../adr/0460-predictive-movement-checks.md)) | Could vanilla physics produce this move from any input? | Fly, speed, step, jesus, no slow, ground spoof | Every action that is physically legal |
| Learned (this design) | Did a human produce this stream of actions? | Automation and information cheats, by their pattern over time | A cheat that copies human play well enough, which then gains little |

The predictive layer bounds each move sideways, matches it exactly up and down, and cancels a move past its allowance ([how the prediction works](anticheat.md#how-the-prediction-works)). It stays as it is. Its [decision record](../adr/0460-predictive-movement-checks.md) names its own blind spots: timer, full speed while sneaking or eating, and everything that is legal.

### What remains after prediction

| Family | Examples | Why no rule catches it | Events exist today |
| --- | --- | --- | --- |
| Aim assistance | Aimbot, kill aura rotations, smooth aim assist | Every rotation is a legal rotation | Yes (`orewyn:player/move`) |
| Click automation | Autoclicker, macros, auto-fish | A click is always legal | Yes (`swing`, `use-item`), at tick resolution only |
| Building automation | Scaffold, tower, fast place inside the limits | Each placement is reachable and visible | Yes (`use-on-block`) |
| Inventory automation | Auto armour, chest stealer, auto totem | Each click is a valid click | Yes (`container-click`) |
| Movement automation | Perfect strafes, pathing bots, farm macros, timer inside the tolerance | The predictor finds an input that explains each move | Yes, from the prediction's result |
| Information cheats | X-ray, ESP, tracers | The client sends nothing unusual at all; only its choices differ | Partly (`dig`, `host:blocks/read`) |
| Combat automation | Reach inside the latency margin, trigger bot, auto block | Each hit is within what latency allows | No (attack event, 0.3.1) |

The predictive layer also feeds this one. For each move it knows which attempt came closest (a walk, a jump, a step, a climb, a glide) and how far the move was past the bound. Those two values are the best movement features available. They live in plugin memory, and inside one plugin the learners read them directly.

## Constraints from orewyn

orewyn's plugin rules decide most of the design before any model is chosen. Each row is a rule that already exists and what it forces.

| Rule | Where it comes from | What it forces |
| --- | --- | --- |
| The anti-cheat is SDK plugins and sees neutral events, never packets | ADR 0006, ADR 0151 | Features come from client events. Packet health reaches a plugin only as neutral figures from the edge. What is missing is reported as a host gap |
| A plugin has no files, sockets, clocks, randomness or threads | Security standards, plugins | The model lives in plugin state and the plugin database. No cloud scoring. Time is ticks |
| A call has a 5 ms soft and 20 ms hard deadline; a copy has 64 MiB | Plugin limits | Small models, and a cap on scoring and on learning work in each tick |
| A replay must reproduce a session | Testing, ADR 0084 | Scoring and learning must be exact, and the model's state must come from inputs the replay holds |
| Scope: world-safe at least, state in components or keyed | Scopes | Per-player state has a fixed size and follows the player |
| orewyn must be at least 2x as efficient as the Java edition's own server; a limit must not move a growth curve | Project instructions, bench gate | A stated cost budget for scoring and learning, and a bench scenario |
| Every queue is bounded; one player's load never costs another | Security standards | Per-player buffers with fixed sizes; overflow drops and counts |
| orewyn is MIT; the known anti-cheats and cheat clients are GPL-3.0 | ADR 0151 | No code or trained weights from them. Cheat clients are run in a lab, never linked or copied |
| Every result can be produced again | Principles, reuse and repeatability | Learning is a pure function of the recorded events. The learning rule is tested in simulation with fixed seeds |

## Architecture

The layer is two loops on the instance: a fast one that scores play in each tick, and a slow one that turns what was seen into the next generation of the model. Every stage is a pure function over plain data, as ADR 0151 asks of each check.

In each tick:

1. **Signals.** The plugin hears the client events (`move`, `swing`, `dig`, `use-on-block`, `use-item`, `held-slot`, `container-click`, `pong`) and reads the connection health from the edge, latency, abilities, blocks, and the predictive layer's result for each move.
2. **Telemetry.** Session figures are kept for each player. This one stream feeds the features and the monitoring tools.
3. **Features.** One extractor for each family folds each event into a fixed-size window for that player.
4. **Window close.** A window closes when it holds enough activity, such as 64 rotation changes while in a fight or 40 clicks. It becomes one feature vector in a bounded queue.
5. **Scoring.** At most a set number of vectors are scored in a tick by the three learners. The result is one calibrated score: how much more likely the window is under cheating than under human play.
6. **Evidence.** The score is added to the player's evidence for that family. Evidence decays, is clipped, and is saved for the account.
7. **Risk.** Evidence maps to a level from 0 to 4 in a shared component, `anticheat:risk`, that any plugin with read access can use.
8. **Response.** Each level has responses: tighten the deterministic checks, probe, alert staff with reasons, mitigate, kick with corroboration.
9. **Labels.** An exact check that fires, a probe result or a staff verdict labels the windows that led to it.
10. **Learning.** Inside its own budget for the tick, each closed window updates the population statistics with a trust weight, and labelled windows enter a bounded store.

Once a day by default, for each family:

1. **Candidate.** A new generation of the model is built from the population statistics and the label store, in small steps spread over many ticks.
2. **Shadow.** The candidate scores live play beside the current generation for a day. Its scores cause nothing.
3. **Gates.** The candidate must still flag every anchor case, must not move the alert rate of trusted players past a bound, and must not have drifted past a bound from the generation before.
4. **Promote or reject.** A candidate that passes becomes the live generation. The last generations are kept for a roll back, and staff see each promotion and rejection with its reason.

A package ships with a seed generation, so a new cluster does not start blank. It observes without alerting until it has seen enough play.

## Signals and features

Each family has its own extractor and its own window. Features are ratios and shapes where possible, so mouse sensitivity, DPI and frame rate do not change them.

| Family | Reads | Features, by example | Window |
| --- | --- | --- | --- |
| Aim | Rotation of each `move` | Speed, acceleration and jerk of yaw and pitch; share of changes that fit no mouse step; overshoot and correction counts; snap then stillness; how yaw and pitch move together | 64 to 128 rotation changes |
| Aim against a target (0.3.x) | The above, entity positions | Angle error to the target over time; delay between a target's move and the rotation that follows; error at the moment of a hit | One fight |
| Clicks | `swing`, `use-item`, arrival time | Mean, spread, skew and kurtosis of intervals; entropy; runs of equal intervals; rhythm that ignores what happens on screen | 40 clicks |
| Building | `use-on-block`, rotation, movement | Where on the face the cursor lands; rotation between placements; interval regularity; placing while moving backwards over an edge | 30 placements |
| Inventory | `container-click` | Time between clicks against the distance between slots; clicks while moving; identical orders of slots | 20 clicks |
| Movement automation | The predictor's closest attempt and the distance past its bound | How often inputs change exactly on a tick; yaw that snaps to fixed angles; a path that repeats over minutes | 200 moves |
| Mining | `dig`, `host:blocks/read` | Share of ores that were hidden when the tunnel turned towards them; ore found for each block dug, against depth; straightness of the path to hidden ore | 30 minutes of mining |
| Combat (0.3.1) | Attack events, latency | Reach after rewinding to what the client saw; time from a target entering reach to the hit; speed of target switches | One fight |

Two kinds of feature apply to every family:

- **Context.** Latency, its jitter, the game mode and the client brand travel with each vector. A window taken while the connection was unstable is dropped, not scored.
- **The player's own baseline.** The state keeps a running mean and spread of each feature for that player. A sudden shift inside a session is the mark of a cheat being switched on, and a change-point test over the baseline catches it even when both halves look human.

The existing sensitivity check of the movement checks already computes one of the aim features. Its arithmetic moves into the shared feature code, so there is one copy.

### Packet oddities

An oddity is a client doing something in a way no real client does, even when each action is legal. It is its own family, and it is the family that suits self-learning best: the vanilla client dominates any population, so its habits are learned within hours and with no labels.

A plugin cannot see packets ([ADR 0006](../adr/0006-one-protocol-variant-behind-the-edge.md)). Oddities therefore come from two neutral sources: the order and shape of the client events, which exist today, and connection health figures that the edge would report, which are a host gap.

| Oddity | Example | Source | Exists today |
| --- | --- | --- | --- |
| Order inside one client tick | A real client sends its rotation, then the swing, then the use. A bot sends them in its own order | `seq` of the client events | Yes |
| Impossible sequences | A dig that finishes and never started; the held slot set to the slot already held | Client events | Yes |
| Missing or needless actions | No position refresh once a second while standing still; position sent with no change | `orewyn:player/move` | Yes |
| Rhythm | A real client sends 20 moves a second. Bursts after silence (blink), a steady other rate (timer), perfectly even spacing | Moves in each tick; arrival time | Partly |
| Answers to the instance | A pong before its ping could have arrived, out of order, or too regular | `orewyn:player/pong`; edge figures for the rest | Partly |
| Refused bytes | Packets the edge dropped as invalid for the state, unknown or too long; share of the packet budget used | Edge counters | No |
| Claims that disagree | A vanilla brand with an order of actions no vanilla client makes | Client information and the learned order | Yes |

The learner is a count of short sequences of event kinds, within a tick and across ticks, over the whole population. A player's score is how rare their sequences are. Counts are kept apart for each protocol version and client brand group, so a population of modded clients has its own normal, and a new game version is learned as its players arrive.

An oddity is not proof of cheating: honest mods, bridges and poor connections are odd too. Oddity alone reaches staff review at most. It also travels as context with every other family's windows, where an odd client and inhuman aim together weigh more than either.

### Highly repeated behaviour

People vary and machines repeat. Repetition is a family of its own that reads every stream the other families read, and it needs only events that exist today.

| Kind of repetition | Example | Measure |
| --- | --- | --- |
| Exact repeats | The same rotation change, click interval, cursor spot on a block face or order of slots, again and again | Share of values that equal an earlier one; length of the longest run |
| Loops | A farm macro, an auto-fisher or a pathing circuit that returns to its start on a fixed period | Self-similarity of the position and action streams at delays from seconds to minutes; the period and how sharp it is |
| Low variety | A stream built from very few distinct moves | Entropy of the actions and intervals; how far the stream shrinks when its repeats are folded |
| Replayed templates | The same recorded motion played back, as humanised cheats do | A fingerprint of each window's shape, and how often a fingerprint returns in a session and across sessions |
| Shared scripts | Many accounts running one script | The same fingerprints on different accounts, counted across the cluster |
| Fixed reactions | The same delay, to the tick, between an event and the response to it | Spread of the reaction delays |
| Timed commands | A command sent on an exact interval | Interval regularity of `orewyn:player/command`; only the timing and a hash of the line are used, never chat |

Some honest play is repetitive: farming, bridging practice, mining a tunnel, holding a key down. The population model learns how much repetition real players show in each activity, and the score is the repetition beyond that. A fingerprint is a 64-bit hash, kept in a small set for each player and a count sketch for the cluster, so memory stays fixed.

Many communities allow idle farms and some allow macros, so what repetition leads to is a setting: ignore, staff review (the default) or the full responses. Fingerprints shared between accounts go to staff review whatever the setting, because they point to a bot farm.

### Item duplication

Duplication differs from the other families. It is not a way of playing but a broken rule: that only the game makes items. The instance owns every inventory, and a property test shows that no sequence of clicks makes an item ([ADR 0246](../adr/0246-the-instance-owns-every-inventory.md)). A dupe on orewyn is therefore a bug in the instance or in a plugin, and identifying one does two jobs: it stops the player who uses it, and it hands the developers the proof.

| Signal | What it shows | Kind | Needs |
| --- | --- | --- | --- |
| Item ledger: for each kind of item, what entered the world (mined, crafted, looted, traded, given by a command or a plugin) against what left it | Stock that rose with no source is proof of a dupe | Exact | Item flow from the host (a gap) |
| Twin items: the same fingerprint of an item that should be one of a kind (name, enchantments, damage, contents) in two places | Proof, for items that do not stack | Exact | Read access to inventories (a gap) |
| Gain against activity: a player's gain in valuable items an hour, against the mining, crafting and trading the same player did | Wealth with no work behind it | Learned from the population | The ledger for each player |
| The ritual: the actions that come before a gain, such as clicks in the tick before a disconnect, join and leave loops, or one sequence repeated with the stock rising each round | An attempt, even one that fails | Learned by the oddity and repetition families | Exists today (`container-click`, joins and leaves) |
| Flow between accounts: valuable items streaming from one account to many | Duped goods being spread | Learned from the population | The ledger for each player |

- **Known dupes teach.** The action sequence of a confirmed dupe becomes an anchor, so the same attempt is recognised on any account afterwards.
- **Response.** Exact proof alerts staff with the trail: who, which items, how many and where they went. Removing items cannot be undone, so it stays a staff decision.
- **A bug report.** The kept windows around a proven dupe are the steps to reproduce it. The monitoring files them for the developers.

Until the host offers item flow, only the ritual is visible.

## Models

Each family has three learners, and all three learn on the cluster from live play. None needs data from outside the cluster.

| Learner | Learns | From | Labels | Alone, it can reach |
| --- | --- | --- | --- | --- |
| Population model | What play looks like on this cluster | Every window, weighted by trust | None | Alert |
| Player baseline | This player's own normal, and a sudden change from it | That player's windows | None | Raises evidence |
| Supervised model | What separates confirmed cheating from trusted play | The label store | Produced by live play | Every response |
| Sequence model for aim (later) | The raw shape of 128 rotation changes | The label store | Produced by live play | Every response |

### The population model

It answers how rare a window is among all the play the cluster has seen.

- **Quantile sketches.** For each feature, a small fixed sketch tracks the population's distribution. A feature value becomes its percentile, cut into integer buckets. This also makes features comparable across families.
- **Half-space trees.** An ensemble of trees cuts the bucketed feature space at fixed places and counts the windows that land in each cell. A window in sparse cells is rare. Learning is adding to counters, so it costs the same as scoring.
- **Forgetting.** Counts decay with a half-life of 14 days by default, so the model follows new game versions, new mods and changing habits.
- **Context.** Counts are kept apart for each game mode and world group. Normal play in a minigame is not normal play in survival.

### The supervised model

Live play labels itself. Each source below marks windows without anyone recording a dataset.

| Label source | Label | Strength |
| --- | --- | --- |
| An exact check fires (prediction, pitch, flight flag) | Cheat, for the windows around it | Strong for that moment; weak for other families |
| A probe fails (bait hit, impossible reach under ping bracketing) | Cheat | Strong |
| A staff verdict | Cheat or clean | Strongest |
| Trusted play: an account with 20 or more clean hours and passed probes | Human | Weak, but plentiful |

Labelled windows go into a bounded store for each family: 20,000 windows by default, balanced between the labels, with a cap for each account. Each generation, small boosted trees are fitted to the store inside the plugin. Features are already integer buckets, so fitting a tree is counting, and the work is cut into steps that fit the per-tick budget.

A family keeps the seed's supervised model until its store holds enough: 200 cheat windows from 10 or more accounts by default.

### Learning from known cheaters

A known cheater is the best teacher of what cheating looks like. The model learns from them as cheaters, in a second population kept beside the first.

| Who counts as known | How it is known | What is learned from |
| --- | --- | --- |
| A client that names itself | The client checks match its brand or channels | Its play while observed, labelled with the client's name |
| A player an exact check convicts | Prediction, the flight flag, a failed probe | The windows around each flag, strongly; the rest of the session, weakly |
| A player staff confirm | `/ac verdict <player> cheat` | Their kept windows and their stored history, labelled after the fact |

- **A cheater population.** The same sketches and half-space trees count the windows of known cheaters. A window's score is then how common it is among cheaters against how common it is among trusted players, which is exactly the ratio the evidence rule adds up.
- **Named cheats.** Where the cheat client is known, the label carries its name. An alert can then say what a player's aim resembles, and the monitoring shows which cheats are in use on the cluster.
- **Not all of a cheater's play is cheating.** Cheats are switched on and off. Windows near an exact flag count fully; a cheater's other windows count more the rarer they are among trusted players.
- **Observe before the kick.** Today a known cheat client is kicked on its first tick in play, so nothing is learned from it. A setting lets a known cheater play on for a set time while the exact checks keep cancelling what the cheat does. Their windows go to the cheater population and the anchors.
- **Guards.** Only exact sources and staff verdicts make someone known; the model's own score never does. One account gives at most 1% of the cheater population, so a single cheater does not define cheating.

### Why these models

- **They learn from a stream.** Sketches and counters update one window at a time, in fixed memory.
- **They are exact and cheap.** Everything after feature extraction is integer arithmetic: the same result on every machine and in every replay.
- **They explain themselves.** A rare cell or a tree path names the features that moved the score. An alert can say them in words.
- **Published results support simple models on good features.** A 2026 study of aimbot detection without a client component reports a decision tree at 96.2% accuracy with a 2.68% false positive rate, and a stacked LSTM at 88.6% with 0.97% ([YAACS](https://arxiv.org/abs/2607.04336)). The trees' weakness is false positives on a single window, which the evidence stage removes.

A detector for shooters that reads only pitch and yaw reports high detection across several games ([XGuardian](https://arxiv.org/abs/2601.18068)). That supports a later sequence model over raw rotations: a small temporal convolution with 8-bit weights. Its estimated cost is 0.3 to 1 ms a score, and it would also have to learn inside the budget, so it waits for a measured need.

### The seed generation

The package ships with generation zero, built by the project from synthetic cheats in `orewyn-testclient` and from open-source cheat clients run in a lab. It gives a new cluster a starting model and the first anchor cases. Everything after it is learned on the cluster.

### Where the model lives

- The live generation and the counters are plugin state, saved through the save hook, and rows in the plugin database. A start loads them through database replies, which the replay records.
- The reader parses stored state with a limit on every count and has a fuzz target, like every reader of outside bytes.
- Each state carries a hash of the feature layout. After a plugin update that changes a feature, that family starts again from the seed and says so in the log.
- In a cluster of several instances, each copy writes its count changes to the database. Counts are sums, so they merge. One copy holds a lease and builds the candidates; every copy loads a promoted generation.

The sketches, the half-space trees and the tree engine are generic and have no anti-cheat in them. They belong in `orewyn-satchel`, where any plugin can use them.

## Evidence and decisions

No single window decides anything. A window score is a small piece of evidence, and only accumulated evidence reaches a response.

Each window gives a log-likelihood ratio, clipped so that one window cannot dominate. Evidence for a player and a family is updated as:

```latex
E_{t} = \max\bigl(0,\ \lambda^{\Delta t} E_{t-1} + \operatorname{clip}(\ell_t,\,-c,\,+c)\bigr),
\qquad
\ell_t = \log\frac{P(x_t \mid \text{cheat})}{P(x_t \mid \text{human})}
```

- **Decay.** λ gives a half-life of 30 minutes of active play by default. Old suspicion fades, and an honest player's odd moments do not add up.
- **Floor at zero.** Human-looking play removes suspicion but cannot bank credit for later cheating.
- **Persistence.** Evidence is saved for the account in the plugin database. Leaving and joining again does not reset it, and it follows the player between instances.

### Thresholds calibrate themselves

Four thresholds map evidence to the risk levels watch, probe, alert and act. Each generation sets them from the evidence that trusted players reached on this cluster in the last 14 days: the alert threshold is the lowest value that keeps alerts on trusted players inside the budget. An admin picks a strictness (`low`, `standard`, `high`), not raw numbers.

| Level | Proposed budget | How the cluster knows it holds |
| --- | --- | --- |
| Watch, probe | None; invisible and free for the player | Not needed |
| Alert | At most 1 alert on a trusted player in 1,000 player-hours | Measured all the time on the cluster's own play. Staff verdicts show what share of alerts were right |
| Act (kick) | At most 1 false kick in 100,000 player-hours | Only after about 300,000 verified hours on that cluster |

The last row sets the response policy. To show a rate below 1 in N hours with 95% confidence takes about 3N hours with no event. A cluster with 100 players online on average logs 2,400 hours a day and gets there in about four months; a small one never does. Until then, evidence from the model alone never kicks.

### Corroboration

A kick needs evidence at the act level and one independent source: a failed probe, a flag from a deterministic check, or act-level evidence in a second family. Each source is weak alone; together their false rates multiply.

## Responses

The model's job is to decide where the exact checks should look harder. Responses grow with the risk level, and the first three levels cost an honest player nothing.

| Level | Response | The player notices | Default |
| --- | --- | --- | --- |
| 0 Clear | None | No | On |
| 1 Watch | Windows close sooner and are kept for review | No | On |
| 2 Probe | The exact checks tighten their tolerances for this player; targeted probes run | No | On |
| 3 Alert | Staff get an alert with reasons and the kept windows | No | On |
| 4 Act | Mitigation: cancel the suspect action. Kick, with corroboration | Yes | Mitigation off; kick on with corroboration |

A ban is never automatic. The host offers no ban call to plugins today, and the decision stays with staff.

### The risk component

`anticheat:risk` is a shared component on each player: one level for each family and one overall. It is the only output other plugins need.

- The movement checks read it to shrink their allowance for a risky player.
- A ranked queue or a tournament plugin can read it to hold a player for review.
- It is a component, so it moves with the player between regions and needs no contract call.

### Probes

A probe is an exact test that is too costly or too visible to run on everyone. The risk level chooses who gets one.

| Probe | Tests for | Needs |
| --- | --- | --- |
| Ping bracketing: a ping before and after each world change the player reacts to | Reach, timer and reaction cheats, by removing the latency doubt | Exists (`ctx.ping`, `orewyn:player/pong`) |
| Translation-key and channel probes | Hidden cheat clients | Signs (0.2.1), already in the anti-cheat design |
| Bait entity: a target only an automated aim would hit | Kill aura | Entities and the attack event (0.3.0, 0.3.1) |
| Bait ore: an ore only this player is sent | X-ray | A per-player block view at the edge (a host gap) |

### Alerts with reasons

An alert names the family, the level and the three features that moved the score most, in words. For example: "Aim: 92% of pitch changes in the last 6 fights fit no mouse step; rotation follows the target within one tick." Staff with the permission `anticheat.alerts` receive it; the flagged player does not.

Three commands complete the loop: `/ac why <player>` shows the evidence, `/ac windows <player>` lists the kept windows, and `/ac verdict <player> cheat|clean` records a label and resets or confirms the evidence.

## Learning from live play

The model learns from every player on the cluster, as they play, with no recording campaign and no data leaving the cluster. The owner chose this on 2026-12-23.

### What is observed and what is kept

Every client event, the connection health and the client information of every player are observed all the time. Raw events are folded into windows at once; only the forms below are kept.

| Data | Kept as | Bound | Default retention |
| --- | --- | --- | --- |
| Population statistics | Sketches and cell counts, with no player identity | About 1 MiB a family and context | Decays, half-life 14 days |
| Player baseline | Means and spreads, in the player's component and account row | 512 bytes a player | 30 days after the player was last seen |
| Label store | Feature vectors with label, source and account | 20,000 windows a family | Until displaced; anchors stay |
| Kept windows | The raw events of windows that raised a player to watch or above | 50 a player | 7 days |
| Session telemetry | One summary a session, for monitoring | A fixed record | 30 days |

### Trust: how much a window teaches

Not every window teaches the population model equally. Each has a weight from 0 to 1, the product of four factors.

| Factor | Weight |
| --- | --- |
| Time the account has played on the cluster | 0 for the first 2 hours, rising to 1 at 20 hours |
| The player's risk level | 1 at level 0, a half at level 1, 0 from level 2 |
| An exact check fired in the session | 0 for the whole session |
| The connection was unstable | 0 for that window |

Three limits apply on top:

- **A cap for each account.** One account gives at most 1% of a family's weight in a day, however long it plays.
- **A cap for each address.** One address (an IPv6 `/64` counts as one) gives at most 2%.
- **Trimming.** The rarest 2% of windows under the current model do not update the population counts. It is a fixed share, not a score threshold, so the model cannot narrow itself step by step.

### Cold start

A new cluster runs on the seed generation and the player baselines. The population model alerts for a family only after 5,000 windows from 30 or more accounts. A cluster too small to reach that keeps the seed, the baselines and the exact checks.

### Gates on each generation

A candidate becomes live only if it passes every gate after its day in shadow. A rejected candidate changes nothing, and staff are told which gate failed.

| Gate | The candidate is rejected when |
| --- | --- |
| Anchors | Any anchor case scores below its required level. Anchors are the seed's cases and every cheat window confirmed on the cluster by staff or a probe. Only staff can remove one |
| Alert rate | Its alert rate on trusted players in shadow is more than twice, or less than half, the live one |
| Daily drift | Any feature's population percentiles moved more than 5 points since the last generation |
| Total drift | Any feature moved more than 20 points from the last baseline staff approved |
| Cost | Its scoring cost is over the budget |

Staff commands control the loop: `/ac model status` shows generations and gate results, `/ac model rollback <family>` returns to an earlier generation, `/ac model freeze` stops learning, and `/ac model approve` accepts the current population as the new baseline after a real change such as a game update.

### Testing the learning rule

A model that changes by itself cannot be checked once before release. What ships is the learning rule, so the rule is what the deterministic checks test. One `xtask` command runs simulated populations from test-client behaviours with fixed seeds.

| Simulation | Passes when |
| --- | --- |
| Clean population, 30 simulated days | The alert rate stays inside the budget |
| 5%, 15% and 30% cheaters present from the first day | Those cheaters still reach alert, and the population percentiles stay within the drift bound of the clean run |
| A group that shifts a little each day | A gate rejects the generations, or every anchor still flags |
| A flood of new accounts | The population statistics do not move |
| 90 simulated days with no staff input | The alert rate does not climb: no self-confirming loop |
| An abrupt honest change, as after a game update | Alerts do not flood, and the model follows after one staff approval |
| The same recording twice | Identical generations, bit for bit |
| The bench scenario | Scoring and learning stay inside the cost budget |

## Poisoning and drift

Cheaters are in the live data from the first tick, and some will try to steer what the model learns. This is the main risk of self-learning. Each row is a way the live data goes wrong and the guard against it.

| What goes wrong | Without a guard | Guard |
| --- | --- | --- |
| Cheaters are present while the model learns | Their play fills the counts and becomes normal | A session with an exact-check flag teaches nothing. Risky players teach less or nothing. The rarest 2% is trimmed. The seed's anchors must still flag |
| A group shifts its play a little each day | Normal follows them until a cheat fits inside it | Caps for each account and address; the daily and total drift gates; anchors |
| A flood of new accounts | Many small voices add up | New accounts have weight 0 for 2 hours of play; the address cap |
| A cheater earns trust for 20 hours, then cheats | Their windows are in the store as human | Trusted-play labels are weak. When an account is later confirmed, its earlier windows are removed from the store. Its share of the counts was capped and decays out |
| False staff verdicts, by mistake or to frame a rival | The supervised model learns the wrong side | Verdicts need a permission and are logged with their author. One account's windows are capped in the store. Cheat labels otherwise come only from exact sources |
| The model feeds itself | It flags unusual honest players, stops learning from them, narrows, and flags more | Trimming is a fixed share. Exclusion beyond it needs an exact source, not the model's own score. The alert-rate gate. A staff verdict of clean puts the player's windows back as human |
| Honest play changes: a game update, a new mod, a new input device, a new minigame | False alerts rise | Forgetting, separate contexts, and the shadow day, which shows the shift before it can alert. Staff approve the new baseline |
| A new cheat appears | No label knows it | The population model and the baseline shift see it as rare or sudden. Probes confirm it. The confirmed windows become labels and anchors, and the next generation knows it |

The last row is the self-developing loop the owner asked for: rarity raises suspicion, an exact test confirms, the confirmation teaches the model.

Each generation produces a drift report for staff: which features moved, by how much, and which accounts moved them most. An account that drives drift is itself a suspect, so its share of the drift is a feature.

One limit has no guard. On a cluster where most players use the same cheat, the population model learns that cheat as normal. The seed, the anchors, the supervised model and the exact checks still work, and the total drift gate stops the learning and tells staff.

## Real-user monitoring

Real-user monitoring here means tooling that observes real players' sessions from the instance: client behaviour, latency and packet health, for staff and for the model. A vanilla client cannot run an agent, so nothing is measured on the client itself.

It is a feature of the one plugin, on the same telemetry stream that feeds the model. The figures are extracted once and used twice. An admin who wants monitoring without the model turns learning off with a setting.

| Group | Figures | Exists today |
| --- | --- | --- |
| Connection | Round trip and its jitter; packets in each tick by kind; bursts; share of the packet budget; refused packets | Round trip only; the rest needs edge figures |
| Client | Brand, protocol version, channels, view distance, locale | Yes |
| Experience | Time from connect to play; setbacks an hour; cancelled actions; kicks and disconnects with their reasons | Setbacks and cancels of the anti-cheat's own; the rest needs edge figures |
| Anti-cheat | Risk levels and evidence over time; flags by check; probes and their results | With this design |
| Model | Generation, gate results, drift, alert rate, share of alerts staff confirmed | With this design |

### Tools for staff

- **Session view.** `/ac session <player>` shows one player's live figures and risk, in a menu.
- **Session timeline.** An ordered record of one session: joins, latency spikes, setbacks, flags, level changes, probes and verdicts. It answers what happened to a player and why.
- **Population health.** `/ac health` shows the median, 95th and 99th percentile of each figure, split by client brand, protocol version, world and latency band.
- **Regression alarm.** A sudden rise in setbacks or alerts after a plugin update or a promoted generation alerts staff and names the change.
- **Metrics export.** The same figures go to the metrics of milestone 0.7.0 when they exist. Until then they are tables in the plugin database.

### Why it belongs with the model

- **It separates lag from cheating.** A window is judged with the connection's health beside it, and dropped when the connection was unstable.
- **It watches the anti-cheat itself.** Setbacks an hour for players with a clean record is the anti-cheat's false positive rate, visible before anyone complains.
- **It watches the learning.** Drift, gate results and the share of confirmed alerts show whether self-learning is helping or wandering.

## Fit with orewyn

The whole anti-cheat is one plugin, by the owner's decision of 2026-12-23. It replaces the three packages of [ADR 0151](../adr/0151-the-anticheat-as-sdk-plugins.md) and keeps everything they do, the prediction of [ADR 0460](../adr/0460-predictive-movement-checks.md) included.

### Code layout

| Piece | Place | Why there |
| --- | --- | --- |
| The plugin | `plugins/anticheat/`: one package and one plugin ID (`anticheat:core` is proposed) | One thing to install, approve and configure. Each feature is a setting: `gate`, `client`, `movement`, `predict`, `learn`, `monitor`, and one for each family |
| The checks, the prediction, the extractors and the monitoring | Modules of that crate, one for each feature, each a pure function over plain data | The rule of ADR 0151 for a check stays; only the packaging changes. The existing code moves with its tests |
| Sketches, half-space trees, tree fitting and scoring | A module of `orewyn-satchel` | Generic; other plugins can learn and score with it |
| The learning-rule simulation and the seed build | `xtask` commands | One command for each repeatable result |
| Synthetic cheats and honest behaviours | Behaviours of `orewyn-testclient` and `bench/behaviours` | Reuses the existing behaviour mechanism |

The plugin is an extension with the roles game and proxy, in the protection band. It requests no network permission. On a proxy only the features that need no world run: the login gate, the client checks and the connection figures of the monitoring.

One plugin has four costs, and the design accepts them:

- **One set of permissions.** An admin approves everything the anti-cheat can do at once, not feature by feature.
- **One scope.** The login gate needs instance scope, so the plugin runs as one copy for all worlds at first, and its work in a tick runs on one thread.
- **One fault domain.** A trap in any feature restarts the whole anti-cheat, and repeated traps turn all of it off. Each feature therefore handles its own errors and none can panic.
- **One ID to migrate.** Configs that name `anticheat:gate`, `anticheat:client` or `anticheat:movement` change to the one ID and its settings.

The prediction is unchanged by the move. It still cancels a move in the decide handler, and the recorded vanilla courses remain its proof: every one must pass against the one plugin.

### State and scope

- **Evidence and baselines** are a fixed-size component of about 512 bytes on each player. A component follows the player between regions and later between shards.
- **Open windows** are ring buffers in plugin memory, about 4 KiB a player, saved through the save hook. A world move drops them; that loses a few seconds of features and nothing else.
- **The prediction's state** stays in plugin memory, as ADR 0460 decided.
- **The live generation and the counters** are plugin memory, saved through the save hook and written to the database.
- **The label store, account evidence and session summaries** are tables in the plugin database. Replies arrive as bus messages, which the replay already records.
- The plugin runs at instance scope first, because the login gate needs it. All other state is keyed by player or world, so world scope follows once the gate's state is in the database.

### Determinism

The same events give the same scores and the same generations on any machine. Feature arithmetic uses WebAssembly floats, which the host already makes exact (NaN canonicalisation on, relaxed SIMD off). Everything after that is integer. Where learning needs a random choice, such as which window the store displaces, it uses a hash of the window, not a random source. Nothing iterates a hash map where order matters.

### Cost budget

| Item | Budget at 200 players in one copy | Basis |
| --- | --- | --- |
| Telemetry and feature extraction | Under 1 microsecond an event | Estimate |
| Scoring | At most 4 windows a tick; about 2 are due on average | Estimate: one window a player every 5 seconds |
| Population learning | A few microseconds a window: about 300 counter updates | Estimate |
| Fitting a generation | At most 0.3 ms a tick; a family's trees take minutes of ticks | Estimate: about 500 million bucket counts |
| The learning and monitoring features together | Under 1.5 ms a tick, 3% of a tick | Proposed limit |
| Memory | Under 16 MiB a copy, of the 64 MiB limit | Proposed limit; one family's store is loaded at a time, about 2.5 MiB |

A new bench scenario with fighting, clicking and building behaviours measures these, with learning on. Every queue is bounded; when one is full the oldest entry is dropped and counted.

### Privacy

The owner's decision is that every player is observed, as they play, with no opt-in. Behaviour features describe a person's habits, so the design still limits what is kept and where it goes.

- Everything stays in the cluster. The plugin cannot open a socket.
- The population model holds counts, not people.
- Raw events are kept only for windows that raised a player's risk, for 7 days by default. Evidence and session summaries are kept 30 days. All are settings.
- A command removes one account's stored data.
- Recognising a person across accounts from their play is out of scope.

Some countries require telling players about tracking of this kind. Whether orewyn shows a notice by default is an open decision below.

### Settings, tests and documents

Every action and limit is a plugin setting with a default (ADR 0116). Extractors and learners have unit tests on recorded streams. Scenario tests assert what a player and an operator see, at every declared scope, and a replay test asserts the same generations twice. The implementing change updates `docs/design/anticheat.md`, the package READMEs and the skills, answers the six security questions for each new reader, command and setting, and adds five ADRs: one plugin for the whole anti-cheat, self-learning and its guards, the risk component and response policy, monitoring and the edge's health figures, and data and privacy.

## Host and SDK gaps

The first two phases need nothing new from the host. The gaps below limit later phases, and they belong on the critical path, as the anti-cheat design already says of its gaps.

| Gap | Needed for | Without it |
| --- | --- | --- |
| Connection health from the edge for each player in each tick, in neutral terms: packets by kind of action, bytes, bursts, refused packets with a neutral reason, share of the packet budget, keep-alive timing | Packet oddities, monitoring | Only the order of events and the round trip are known. This is the largest gap, and the only one that changes the edge |
| Arrival time on each client event, as an offset inside the tick, recorded in the replay | Click, inventory and rhythm features | Events carry only their order (`seq`). Intervals are known to 50 ms, which hides the shape of fast clicking |
| Time from connect to play, and the reason for each disconnect, as events | Monitoring of the player's experience | Only what the anti-cheat itself did is known |
| Attack and use-entity events, entity positions, ray casts | Combat family, aim against a target, bait entities | Already planned for 0.3.0 and 0.3.1; aim is judged without knowing the target |
| The predictor's result for each move, for the learners | Movement automation features | Closed by the one plugin: the learners read the prediction's result from memory |
| A seeded random stream for a plugin, recorded in the replay | Probe timing a cheat cannot predict | A hash of the tick and a secret setting; weaker, but enough to start |
| A per-player view of blocks at the edge | Bait ores for x-ray | X-ray is judged from mining patterns only |
| Export of a replay for one player and time range | Evidence clips for staff | Kept windows are shown as figures, not played back |
| Whether the last tick overran, readable by a plugin | Dropping windows taken while the instance lagged | Latency jitter is the only lag signal |
| A scenario step that feeds a recorded event stream, and an operator alert as an observation | Scenario tests for this layer | Tests cover extractors and learners natively, and responses only by kick |
| A pool job for pure work ([ADR 0074](../adr/0074-no-copy-sharing-and-no-job-api.md) defers it) | Fitting and the sequence model, only if they miss the cost budget | Fitting stays spread over ticks; the sequence model stays small or is not built |
| Item flow for plugins: each item made, destroyed or moved, with its cause, and read access to inventories | The item ledger and twin items of the duplication family | Only the ritual of a dupe is seen, from clicks, joins and leaves |

The connection health figures must not carry Java packet types, so that only the edge knows packets (ADR 0006). The change that adds them answers the six security questions and bounds every count a client can cause.

## Other adversaries and limits

A learned layer does not end cheating; it bounds how much a cheat can help before it shows. Poisoning and drift have their own section above. The rest:

| Threat or limit | Effect | Answer in the design |
| --- | --- | --- |
| Cheats built to look human | A proof-of-concept aimbot trained on human play stayed hidden from automatic and manual checks ([GAN-Aimbots](https://arxiv.org/abs/2205.07060)) | A cheat that stays inside human ranges gains little. Probes test facts a pattern cannot fake. Features that relate aim to the target need entity positions (0.3.x) |
| The learning rule is public | orewyn is open source, so a cheat author knows how the model learns | Each cluster's model is its own and never leaves it, so a cheat cannot be tuned against it offline. Evidence over long horizons and hidden probes add to that |
| Brief use | A cheat switched on for one fight gives few windows | The baseline shift test, and evidence that persists across sessions |
| Unusual honest input | Controllers, trackpads, tablets, accessibility tools, touch clients behind a bridge, the cinematic camera | They are rare, so the population model sees them as odd. The player baseline and a staff verdict of clean teach it otherwise; rarity alone only reaches staff review |
| Lag | Late packets arrive together and bend every timing feature | Windows from unstable connections are dropped and teach nothing |
| Small clusters | A handful of players is not a population | The seed, the baselines and the exact checks carry a small cluster; the population model stays silent |

Out of scope: a client-side component, hardware bans, finding second accounts, and chat.

## Phases

Seven phases, each with a gate that must pass before the next starts. Phase 0 needs nothing new from the host.

1. **Phase 0: one plugin, telemetry and monitoring.** The gate, the client checks and the movement checks with their prediction move into one plugin with their behaviour unchanged. The feature modules, the monitoring on the figures that exist today, honest and cheating behaviours in the test client, and the simulation harness are added. Gate: every existing anti-cheat test passes against the one plugin, the recorded vanilla courses included, and the session view and population health work on a running instance.
2. **Phase 1: the population model, alert only.** Sketches, half-space trees, player baselines, trust weights, caps and trimming, the packet oddity family on the order of events, the repeated behaviour family, and the ritual of a dupe. Gate: every simulation of the learning rule passes, and the bench scenario is inside the cost budget with learning on.
3. **Phase 2: evidence, labels and generations.** The evidence rule, the `anticheat:risk` component, tighter tolerances in the movement checks, ping bracketing, staff verdicts, the label store, the cheater population, the supervised model with its seed, and candidates with shadow and gates. Gate: the scope comparison test passes.
4. **Phase 3: edge health, arrival time and item flow.** The host changes that report connection health, arrival times and item flow, then the full packet oddity family, click timing, the item ledger and the remaining monitoring figures. Gate: the security questions are answered and the bench curves do not move.
5. **Phase 4: combat and action.** The combat family, aim against a target, bait entities, mitigation and the corroborated kick. Gate: milestone 0.3.1 (attack events) is done, and no false kick in simulation or on the test cluster.
6. **Phase 5: wider families.** Mining, inventory and movement automation. Gate: the same simulations for each family.
7. **Phase 6: the sequence model.** The temporal model for aim, only if the tree model's detection has stopped rising as labels grow.

## Alternatives considered

Each alternative was set aside for a reason that could change; the last column says when to look again.

| Alternative | Why not | Look again when |
| --- | --- | --- |
| A fixed model trained offline from recorded and lab play | The owner chose a model that learns by itself from live data. Offline training survives only as the seed generation | Not planned |
| Learning from all live data with no guards | Cheaters in the data teach the model that cheating is normal | Not planned |
| Sharing what clusters learn with each other | Needs the network permission and sends behaviour data off the cluster | Admins ask for it; then as an opt-in exchange of counts, not of play |
| Learning in a native foundation or host service | Changes the host for the anti-cheat's sake, runs outside the sandbox, and needs a restart to update | Fitting or the sequence model misses the cost budget inside a plugin |
| An external scoring service | Needs the network permission, cannot be replayed, adds delay, and sends behaviour data off the cluster | A large network asks for it |
| A deep model from raw events as the first model | Needs far more labels than a cluster produces, costs more to learn in a plugin, and cannot explain an alert | The tree models stop improving as labels grow |
| The model kicks or bans alone | The false kick rate cannot be shown until a cluster has about 300,000 verified hours | A cluster has them |
| A client-side mod | Vanilla clients cannot run it | Not planned |
| Weights from existing anti-cheat plugins | Their licences and their published accuracy claims are unverified | Not planned |
| Separate packages for the gate, the client checks, the movement checks and the learning (the split of ADR 0151) | The owner chose one plugin for all features. The split gave each part its own scope, permissions and fault domain | One copy at instance scope misses the cost budget on a large instance |

## Open decisions for the owner

Seven choices change the goal or the cost, so they are the owner's. Each has a recommendation. Where the training data comes from is decided: live play on each cluster.

| Decision | Recommendation | Why |
| --- | --- | --- |
| Whether players are told they are tracked | A one-line notice on first join, on by default, that an admin can turn off | Some countries require it, and it costs nothing |
| A host change so the edge reports connection health and arrival times | Yes, as its own milestone on the critical path, like 0.0.10 and 0.0.12 | Packet oddities and most of the monitoring need it. It is the only part that changes the host |
| The budgets | 1 alert on a trusted player in 1,000 player-hours; 1 false kick in 100,000 | They set every threshold |
| The strongest default response | Alert, probe and tighten by default; kick only with corroboration; mitigation opt-in | The kick budget cannot be shown until a cluster has the hours |
| What is kept and for how long | Raw events only for windows that raised risk, 7 days; evidence and summaries 30 days | Enough for staff to review, little enough to hold |
| The plugin's ID | `anticheat:core, in place of the three IDs of today` | One ID for an admin to enable, with a name that does not say one feature |
| Whether a known cheater plays on for a while so the model can learn from them | Yes, for 2 minutes by default, and only while the exact checks cancel what the cheat does | It is the richest source of cheat data, but other players share the world with a cheater for that time |

## Sources

Research figures come from paper abstracts; the full papers were not read. orewyn facts come from the repository, first at commit `0fe1507`.

- [Server-side Anti-cheat in FPS games for Aimbot detection using Deep learning and Machine learning (YAACS)](https://arxiv.org/abs/2607.04336): tree and LSTM accuracy and false positive rates.
- [XGuardian: Towards Generalized, Explainable and More Effective Server-side Anti-cheat in First-Person Shooter Games](https://arxiv.org/abs/2601.18068): aim-assist detection from pitch and yaw alone.
- [Identify As A Human Does (HAWK)](https://arxiv.org/abs/2409.14830): detection without a client component that copies how human reviewers judge.
- [GAN-Aimbots: Using Machine Learning for Cheating in First Person Shooters](https://arxiv.org/abs/2205.07060): a human-like aimbot that evaded detection.
- [Anti-cheat design](anticheat.md), [plugins](plugins.md), [security standards](security.md), [scopes](scopes.md) and [ADR 0151](../adr/0151-the-anticheat-as-sdk-plugins.md) in the orewyn repository.

Public ML anti-cheat plugins for Minecraft exist, but their accuracy claims are their vendors' own and were not used.

Half-space trees are a published method for finding anomalies in a stream (Tan, Ting and Liu, 2011). The paper was not opened for this design, and the sizes given for them here are estimates.
