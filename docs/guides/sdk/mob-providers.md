# Run the mobs of a world

Preview: this API can still change.

A plugin that provides `orewyn:mobs/api` chooses what the mobs of a world do. The bodies, their health, gear, place and saving belong to the instance. Use [`orewyn::mobs`](mobs.md) instead for mobs that your plugin spawns and owns, such as the pet of a minigame.

A world picks its provider:

```toml
[worlds."orewyn:world"]
physics = "vanilla:physics"
mobs = "test:herd"
```

Only a world of the config can name a provider. A [temporary world](../worlds.md#templates-and-copies) has none, so its mobs stand still.

The manifest provides the contract and asks for the blocks and paths that the minds need:

```toml manifest
[[plugin]]
id = "test:herd"
version = "0.1.0"

[plugin.provides]
"orewyn:mobs/api" = "0.1"

[plugin.permissions]
request = ["host:mobs/ground"]
```

## The three functions

- `types(world)` is asked once at load. Answer `orewyn::mob_provider::types` of one `MobType` for each type that you run: its health (a `MobHealth` of a wild and a tamed one), food, whether it can be leashed, its [rules](#rules-of-the-body), and the [items](#items-and-clicks) that it wants and answers. A type that you leave out stands still and has no rules.
- `spawns(world)` is asked once at load too. Answer `orewyn::mob_provider::spawns` of the [spawn lists](#spawn-lists).
- `think(world, mobs)` is one call for the mobs of a world in one tick. Hand it to `Minds::think`, which gives each mob its `MobMind` and encodes what each does. A plugin that changes the batch first, or the answers after, decodes the batch itself, hands it to `Minds::think_batch` and encodes the answers once.

`test/plugins/herd` is a small example.

## Rules of the body

The instance keeps the bodies, and your rules say what happens to them. In a world that you run, vanilla's rules do not apply. Without a rule, a type does not do it.

```rust,ignore
use orewyn::chunks::mobs::{Breeding, Grazing, Laying, MobRules, Shearing, Taming};

// A sheep as in vanilla.
let sheep = MobType {
    kind: "sheep".into(),
    eats: vec!["minecraft:wheat".into()],
    rules: MobRules {
        breeding: Some(Breeding { love: 600, rest: 6_000, growth: 24_000, experience: [1, 7], item: None }),
        shearing: Some(Shearing { table: "minecraft:shearing/sheep".into(), becomes: None }),
        grazing: Some(Grazing { plants: true, turf: true, growth: 60, regrows: true }),
        ..MobRules::default()
    },
    ..MobType::default()
};
```

| Rule | What it says | What your mind does |
|---|---|---|
| `breeding` | Ticks of love after food, ticks of rest after a baby, ticks until the baby is grown, least and most experience, and an [item instead of a baby](#breeding) | Name the [`mate`](#breeding) |
| `taming` | The items, one use in how many tames, and whether it only [trusts](#cats-and-ocelots) | |
| `healing` | The items that [heal](#food-of-a-tamed-mob) a tamed one, and the health that each gives back | |
| `tamed_food` | Only a tamed one takes [food](#food-of-a-tamed-mob) | |
| `shearing` | The loot table, and the type that the mob turns into | |
| `grazing` | Whether a bite takes the plant or the grass block, the seconds that it takes off growing, whether wool grows back | Set `graze` |
| `laying` | The loot table and the sound, which can be empty | Set `lays` |
| `armor` | The items that are the [armour of a tamed one](#armour-of-a-tamed-mob), what repairs them, and whether shears take it off | |
| `gear` | What a new mob can [spawn with](#spawn-gear) | |

- A baby takes its looks from a parent of its type. Food makes it grow faster.
- A sheep, a snow golem and a bogged show that they are shorn and give no more. Another type gives each time. A baby gives nothing.
- A table is one of vanilla or of a data pack. It is rolled for the mob, so it can ask for the variant and the colour of a sheep.
- In vanilla, a mooshroom becomes a `cow`, one bone or item in three tames, a chicken lays from `minecraft:gameplay/chicken_lay` and an armadillo from `minecraft:gameplay/armadillo_shed`.
- A rest or growth of over 2,147,483,647 ticks, more than 1,000 experience, a `one_in` of 0, a healing of 0, a name of over 256 bytes, or more than 64 items in `healing`, pieces of gear or names in `wants` or `clicks` stops the instance at start.

### Cats and ocelots

`taming` can name several items, and any of them does. A wild mob takes such an item as a try to tame it, so it is not food to breed by until the mob is tamed.

With `trusts`, a player wins only the mob's trust, as with an ocelot. It gets no owner and takes no order to sit, and its baby does not inherit the trust. Your mind reads `MobSenses::tamed` for both kinds.

```rust,ignore
use orewyn::chunks::mobs::Taming;

let items = vec!["minecraft:cod".into(), "minecraft:salmon".into()];
let cat = Taming { items: items.clone(), one_in: 3, trusts: false };
let ocelot = Taming { items, one_in: 3, trusts: true };
```

### Food of a tamed mob

`healing` names the items that heal a tamed mob, each with its health in half hearts. A player who uses one on a tamed mob that is hurt heals it, and the item is used up. A mob at full health takes the item as food only if it is one of `eats`. An item that only heals does not have to be one of them.

Set `tamed_food` to have a wild mob take no food at all, so it neither falls in love nor grows by it.

```rust,ignore
use orewyn::chunks::mobs::{Healing, MobRules, MobType};

// A wolf that beef heals, and that breeds by it only when it is tamed.
let wolf = MobType {
    kind: "wolf".into(),
    eats: vec!["minecraft:beef".into()],
    rules: MobRules {
        healing: vec![Healing { item: "minecraft:beef".into(), health: 6 }],
        tamed_food: true,
        ..MobRules::default()
    },
    ..MobType::default()
};
```

## Armour of a tamed mob

Set `armor` in the rules to let the owner of a grown tamed mob dress it. The owner uses one of the `items` on it, and it wears the item in its body slot. A hit then takes a point of durability for each point of damage, and no health. An item that wears out is gone. Damage types in `#bypasses_wolf_armor` reach the mob. The owner repairs a worn item with one of the `repairs`.

Shears do not take the armour off by a rule. A plugin does that, as [shearing gear off a mob](events.md) shows.

A mob that somebody rides takes its armour from [`Mount::wears`](#mounts) instead.

```rust,ignore
use orewyn::chunks::mobs::{BodyArmor, Repair};

let armor = BodyArmor {
    items: vec!["minecraft:wolf_armor".into()],
    repairs: vec![Repair {
        item: "minecraft:armadillo_scute".into(),
        durability: 8,
        sound: "item.wolf_armor.repair".into(),
    }],
};
```

## Breeding

A mob that eats one of its `eats` is in love for the `love` ticks of its `breeding` rule. To have a baby, the mind of one parent sets `mate` to the `id` of the other while both are in love. `MobSenses::peers` lists the mobs of its type, and `MobSenses::near` those of other types. Both say who is `in_love`.

`baby` is the type of the baby. Without it, only mates of one type have a baby, which is of that type. A mate of another type needs it. A pair for which your mind sets no `baby` has none, and so does a `baby` that names no mob.

```rust,ignore
use orewyn::chunks::mobs::MobAction;

// A horse in love has a mule with a donkey in love.
let donkey = senses.near.iter().find(|m| m.kind == "donkey" && m.in_love);
let action = MobAction {
    mate: donkey.filter(|_| senses.in_love).map(|d| d.id),
    baby: Some("mule".into()),
    ..MobAction::facing(senses.yaw)
};
```

The `breeding` rule of the mob that names the mate counts for both parents and the baby. A baby of a third type, such as a mule, takes no looks from its parents.

Set `item` in the rule to drop one of that item instead of a baby, as a sniffer drops its egg. Both parents rest, and the breeding gives its experience and counts for the player as with a baby.

## Turn into another type

Set `becomes` in a `MobAction` to turn the mob into one of another type where it stands, as vanilla does when a zombie drowns.

```rust,ignore
use orewyn::chunks::mobs::MobAction;

let action = MobAction {
    becomes: Some("drowned".into()),
    ..MobAction::facing(senses.yaw)
};
```

- The new mob keeps the name, gear, age, vehicle, riders, lead, tags and plugin values of the old one. It has the health and looks of a new mob.
- A chest on a mount falls off with what it holds. Tameness and other stored data do not carry over.
- A mob that does not despawn still does not. One that can despawn still can.
- The new mob has a new ID, so it gets a new mind. Give its type in `types`, or it stands still.
- A baby that turns into a type with no babies is grown.
- The mob's own type, and a name that is not a mob, change nothing.
- A mob that rides something is asked too. Of its answer, only `looks`, `becomes`, [`turns_away`](#turn-projectiles-away) and [`throws_back`](#throw-projectiles-back) count.

## Mounts

A type with a `mount` can be ridden. Without one, players cannot ride it.

```rust,ignore
use orewyn::chunks::mobs::Mount;

// A horse for two riders.
let horse = MobType {
    kind: "horse".into(),
    mount: Some(Mount {
        seats: 2,
        saddle: Some("minecraft:saddle".into()),
        speed: 0.2,
        jump: 0.7,
        ..Mount::default()
    }),
    ..MobType::default()
};
```

| Field | What it says |
|---|---|
| `seats` | How many riders, 1 to 4. The first one steers |
| `saddle` | The item that saddles it. A player gets on only when it has it. `None` needs no saddle |
| `steer` | The item that the rider who steers must hold |
| `speed` | Its `movement_speed` |
| `jump` | Its `jump_strength` |
| `flight` | Its `flying_speed`, for a mount that flies |
| `breaks_in` | It is [tamed by riding](#taming-by-riding) |
| `wears` | The items of its body slot, such as horse armour or a carpet. See [Gear and chests](#gear-and-chests) |
| `chest` | The columns of 3 slots of its chest, 0 to 5. 0 takes no chest |
| `dashes` | The jump key [dashes](#camels), as for a camel |

A mount that falls is hurt, and then so are its riders. It falls as safely as its `safe_fall_distance` and `fall_damage_multiplier` say, which you set with `set_attribute_any`. A horse of vanilla has 6 and 0.5. A mount with a `flight` has no falls.

A mount that falls is hurt, and then so are its riders. It falls as safely as its `safe_fall_distance` and `fall_damage_multiplier` say, which you set with `set_attribute_any`. A horse of vanilla has 6 and 0.5. A mount with a `flight` has no falls.

- A player saddles a grown one with the saddle item, and gets on with an empty hand or with the `steer` item.
- The client of the rider who steers moves the mount. The instance checks each move against the blocks, the speed, the jump and the flight, and puts the client back.
- The vanilla client steers only some types: a saddled horse, donkey, mule, skeleton horse, zombie horse or camel, a saddled pig with `minecraft:carrot_on_a_stick`, a saddled strider with `minecraft:warped_fungus_on_a_stick` and a happy ghast with a harness. Riders of another type only sit.
- Your mind gets the players who ride the mob in `senses.riders`, the one who steers first. Set `throws` to throw them all off.
- A speed, jump or flight that is not from 0 to 2, seats that are not from 1 to 4, more than 5 columns, more than 64 items in `wears` or a name of over 256 bytes stops the instance at start.

### Camels

Set `dashes` for a `camel` or a `camel_husk`. The client of the rider who steers then dashes when they let go of the jump key. The instance takes that move, once in 55 ticks, and shows and sounds the dash. Without `dashes` it puts the client back.

A camel sits down and gets up when your mind sets `sitting` in its looks:

```rust,ignore
let riders = !senses.riders.is_empty();
let looks = if senses.sitting && riders && senses.pushed {
    MobLooks::default().flag("sitting", false)
} else {
    MobLooks::default()
};
```

- `senses.sitting` says that it sits. `senses.pushed` says that the rider who steers holds the forward key.
- A sitting camel does not move. Vanilla's camel gets up when its rider pushes it on: do that, as the client starts to walk.
- A sitting camel keeps the hitbox of a standing one.

### Gear and chests

A grown mount wears its `saddle` and one of the items in `wears`. It takes `minecraft:chest` if `chest` is above 0.

```rust,ignore
let llama = MobType {
    kind: "llama".into(),
    mount: Some(Mount {
        seats: 1,
        wears: vec!["minecraft:red_carpet".into()],
        chest: 5,
        breaks_in: true,
        ..Mount::default()
    }),
    ..MobType::default()
};
```

- A player uses the mount with the item in the hand. A dispenser does the same.
- The player sneaks and uses the mount, or presses the inventory key while they ride it, to open its screen. The screen has the saddle, the body slot and the slots of the chest.
- The vanilla client has this screen only for horses, donkeys, mules, llamas, camels, skeleton and zombie horses and nautiluses. Other mounts are dressed by hand.
- A wild mount with `breaks_in` takes nothing and has no screen.
- The instance saves the gear and the contents of the chest, and the mount drops them and the chest when it dies.
- To give one mob a chest of its own size, such as the strength of a llama, set `strength` in its [attributes](#attributes-of-one-mob). `chest` must still be above 0.

### Taming by riding

A `Mount` with `breaks_in: true` is ridden as a vanilla horse. A player gets on without the saddle and then does not steer. A mob without an owner takes no saddle.

Your mind decides when the mob gives in:

- `throws` throws the rider off. A wild mount shows smoke.
- `tames` gives the mob to the rider who steers, with hearts. The instance saves the owner. A mob without a rider, or with an owner, stays as it is.

`senses.tamed` says whether the mob has an owner. A horse and its kin (also donkeys, mules, llamas and camels) are not told to sit. A baby gets the owner of a tamed parent. Set `wild_young` in the `MobRules` of the baby's type to have it born wild, as vanilla's foals are.

`senses.variant` is the name of the variant that a mob was given, by your mind, a bucket, its parents or a save, and `None` for a new one, which shows the first. A baby starts with the variant of one parent. For a rarer one, such as the blue axolotl, set another when you first see the baby: it has `senses.parents` and no `attributes` when both parents have [attributes](#attributes-of-one-mob).

`senses.color` is the dye colour of a sheep or a dyed shulker, such as `light_blue`, and `senses.sheared` says that shears took what a sheep or a bogged grows. Set the `color` look to dye a sheep: it stays sheared, and its wool grows back in that colour. A lamb starts with the colour of one parent, and `senses.parent_colors` names both until you set its `color`. To mix them, set that look when you first see the lamb. The instance does not save `parent_colors`.

## Speed and sounds

`senses.velocity` is what the mob moves with, after the physics of the last tick and anything that pushed it since, such as a hit. To change it, answer `jet: Some(Jet::Push(velocity))`, in blocks a tick, for any type. The physics of the tick starts from that velocity, and the drive adds to it.

`level_event` plays a vanilla level event at the block of the mob. Those near see or hear it.

A drive alone does not reach the speed of vanilla's bat. Steer its velocity instead, leave `flight` at `None` so that gravity pulls it as in vanilla, and play 1025 when it takes off:

```rust,ignore
use orewyn::chunks::Vec3;

let Vec3 { x, y, z } = senses.velocity;
let y = y * 0.6;
// East and up: each axis closes a tenth of the gap to its speed.
let push = Vec3::new(x + (0.5 - x) * 0.1, y + (0.7 - y) * 0.1, z - z * 0.1);
action.jet = Some(Jet::Push(push));
action.drive = Drive { ahead: 0.5, ..Drive::default() };
action.level_event = took_off.then_some(1025);
```

## Dolphins

A dolphin swims as a fish does: follow a `PathMode::Swim` path with `walk.swim`, or drive it yourself. To leap out of the water, answer `jet: Some(Jet::Push(velocity))`, in blocks a tick, for one tick: gravity brings it back. The instance never lets it flop. It breathes air: it holds its breath under water for 4,800 ticks, then drowns, so bring it up in time. Drying out on land is yours: use `ctx.damage_any` with `minecraft:dry_out`, which needs `host:entities/any`.

## Parrots

A parrot walks, and flies while its drive has a `flight`: follow a `PathMode::Fly` path with `walk.fly`, or drive it up and down yourself. Vanilla's flying speed is 0.4. With no `flight` it sinks slowly, and no fall hurts it. Sitting, following and dancing are yours.

## Striders

A strider walks on land and on the surface of lava, by the same drive. In lava it rises to the surface. Nothing that burns hurts it, and water and rain do. `looks.flag("cold", true)` shows it shaking and purple. When it is cold, how much it slows and what it follows are yours. For a path over lava, set `can_walk_on_lava` on the `PathQuery`: lava then costs nothing, and a strider in lava starts at its surface. The other costs of vanilla's strider are yours to set: `("fire", 0.0)`, `("fire_in_neighbor", 0.0)` and `("water", -1.0)`. As in vanilla, no path leads from a lake two or more blocks deep up onto a shore level with its surface, so drive the last step yourself.

## Axolotls

An axolotl swims as a fish does (follow a `PathMode::Swim` path with `walk.swim`) and walks on land. The instance never drowns it or lets it flop, so drying out is yours: count the ticks out of water and use `ctx.damage_any` with `minecraft:dry_out`. To play dead, set the look `playing_dead` and stand still, and heal it with `ctx.add_effect_any`. Both need `host:entities/any`. A bucket of tropical fish that you list in `eats` leaves its water bucket.

```rust,ignore
let mut looks = MobLooks::default().flag("playing_dead", self.playing_dead);
if senses.variant.is_none() {
    looks = looks.name("variant", "gold");
}
```

## Drowned

A drowned walks, on land and on the floor of water, when its drive has `flight: None`. It swims while its drive has a `flight`: follow a `PathMode::Swim` path with `walk.swim` and stay with `Drive::AFLOAT`, as for a fish. Out of water it walks either way. Vanilla's drowned swims with an `ahead` of 0.345, 1.5 times its speed of 0.23; with less than about 0.3, it hardly moves in water. The instance never drowns it. The trident in its hand is [spawn gear](#spawn-gear), and a throw is a [shot](#fight) of `MobProjectile::Trident`.

## Guardians, turtles, frogs, tadpoles and nautiluses

These swim while they are in water, as a fish does (follow a `PathMode::Swim` path with `walk.swim`, or drive them yourself), and fall or walk out of it. They differ as in vanilla:

| Type | In water | On land | Out of water |
|---|---|---|---|
| Guardian, elder guardian | Sinks; a current pushes it | Flops | Never suffocates |
| Turtle | Sinks | Walks | Breathes |
| Frog | Holds its height | Walks, takes 5 less from a fall | Breathes |
| Tadpole | Sinks | Flops | Suffocates |
| Nautilus | Holds its height | Walks | Suffocates |
| Zombie nautilus | Holds its height | Walks | Breathes |

Hold one that sinks with `Drive::AFLOAT`, and one that holds its height with `Drive::HOVER`. A guardian and a turtle push ten times as hard as a fish for the same input, and a frog and a nautilus push by the `speed` of their drive.

`looks.flag("moving", true)` draws the spikes of a guardian in and beats its tail. `aims` in its `MobAction` points the beam of a guardian, or the tongue of a frog, at a player or a mob: `MobTarget::Entity(id)`, `Nobody` to end it, or `Keep`. It only shows: the damage of a beam and what a frog eats are yours. It is not saved. A frog shows its tongue only in the pose `using_tongue`.

## The heads of the Wither

`heads` in the `MobAction` of a Wither says whom each head looks at: the middle head, the head on its right and the head on its left, in this order. Each is a `MobTarget`, as `aims` is: `Entity(id)` for a player or a mob, `Nobody` to look ahead, or `Keep`.

```rust
action.heads = [MobTarget::Entity(player), MobTarget::Entity(mob), MobTarget::Keep];
```

The heads only look: whom the Wither attacks is its `target`, and each skull is a [shot](#fight) of yours. They are not saved.

## Attributes of one mob

A `MobType` and its `Mount` give values to a whole type. To give one mob its own, set `attributes` in its `MobAction`:

```rust,ignore
use orewyn::chunks::mobs::{MobAction, MobAttributes};

let born = senses.parents.map(|[a, b]| MobAttributes {
    speed: f64::midpoint(a.speed, b.speed),
    jump: f64::midpoint(a.jump, b.jump),
    health: f32::midpoint(a.health, b.health),
    strength: a.strength.max(b.strength),
});
let action = MobAction {
    attributes: senses.attributes.is_none().then(|| born.unwrap_or(self.wild)),
    ..MobAction::facing(senses.yaw)
};
```

- `strength` is the columns of 3 slots of its chest, up to 5. 0 takes the `chest` of the type.
- The instance keeps them and saves them with the mob. `senses.attributes` gives them back, also after a restart.
- A rider moves the mount at these values, and the instance checks the moves against them. `health` is its `max_health`.
- A mob that you steer moves at the `speed` of your `Drive`, so read it from `senses.attributes`.
- A baby of two mobs with attributes has `senses.parents` until you give it its own. They are not saved.
- A speed or jump that is not from 0 to 2, a health that is not above 0 and at most 1024, or a strength above 5 is refused and logged.

## Fight

The instance picks no target for your mobs. Your mind does it, with two fields of `MobAction`.

`target` sets whom the mob goes for. `MobTarget::Keep` changes nothing. `MobTarget::Entity(id)` takes the `id` of a player in `MobSenses::players` or of a mob in `MobSenses::near` or `peers`. `MobTarget::Nobody` leaves them. The instance also leaves a target that dies, leaves the world or goes into creative or spectator. In peaceful, a mob cannot go for a player.

`attack` does one attack in this tick. Set it only when your mind wants an attack, and keep your own count of ticks between two.

| `MobAttack` | What happens |
|---|---|
| `Bite` | A hit on the target with the `bite` of the type |
| `Hit` | A hit on the target with your damage (0 to 1024) and up to 8 effects |
| `Shoot` | An arrow, snowball, ice ball, small or large fireball, dragon fireball, wither skull, breeze wind charge, llama spit or trident from the eyes of the mob to the point `at`, or a shulker bullet at whom the mob goes for. At most one in 5 ticks |

A hit of 0 damage only gives its effects. An `IceBall` hurts whatever it hits by its speed times 1.3, rounded up, before difficulty and armour. An instant effect has at most level 8. A small fireball lights blocks only while `mob_griefing` is on. `LargeFireball`, `WitherSkull` and `BlueWitherSkull` speed up as they fly and explode where they end; they break blocks only while `mob_griefing` is on. A player who hits a large fireball sends it the way they look. A `ShulkerBullet` leaves the middle of the body and follows the target of the mob, one axis at a time. It takes no account of `at`, `speed` or `spread`, but `speed` must be over 0. A mob without a target shoots none. It does 4 damage and gives Levitation for 10 seconds. A player's hit, an arrow, a thrown thing or an explosion takes it down, it is saved with the world, and there is none in peaceful. A skull does 8 damage, gives Wither II on normal and hard, and heals its mob by 5 when it kills. A blue skull is slower and breaks obsidian. A ghast of vanilla shoots its fireball at 0.1 blocks a tick. A `DragonFireball` speeds up too and does no damage itself: where it ends it leaves a cloud of dragon breath, 3 blocks wide at first and 7 after 30 seconds, which does 6 magic damage once a second to whoever stands in it. A `BreezeWindCharge` does 1 damage to whom it hits and bursts further than the charge of a player, and a fall after it is not spared. A player who hits it sends it the way they look. A breeze of vanilla shoots at 0.7 blocks a tick, with a spread of 5 less 4 for each step of difficulty above peaceful. Llama spit does 1 damage, falls faster than an arrow, and ends at the first block or in water. A llama of vanilla spits at 1.5 blocks a tick with a spread of 10, at a third of the height of its target plus a fifth of the flat distance. A trident flies and hurts as one that a player throws, and nobody can pick it up. A drowned of vanilla throws at 1.6 blocks a tick, at a third of the height of its target plus a fifth of the flat distance, with a spread of 14 less 4 for each step of difficulty.

A tamed mob that sits stands up when anything hurts it. The instance does this, so your mind only reads `MobSenses::sitting`.

The instance does not check reach. Check the distance to the target before a hit. An arrow falls, so aim above a far target.

```rust,ignore
use orewyn::chunks::StatusEffect;
use orewyn::chunks::mobs::{MobAction, MobAttack, MobHit, MobProjectile, MobShot, MobTarget};

// Go for the nearest cow, and poison it when it is near.
let cow = senses.near.iter().find(|m| m.kind == "cow");
let poison = StatusEffect { name: "poison".into(), amplifier: 0, duration: 100 };
let action = MobAction {
    target: cow.map_or(MobTarget::Keep, |c| MobTarget::Entity(c.id)),
    attack: in_reach.then(|| MobAttack::Hit(MobHit { damage: 3.0, effects: vec![poison] })),
    ..MobAction::facing(senses.yaw)
};

// Shoot at a point, at 1.6 blocks a tick with the spread of a skeleton on normal.
let shot = MobAttack::Shoot(MobShot {
    projectile: MobProjectile::Arrow,
    at: aim,
    speed: 1.6,
    spread: 6.0,
});
```

`MobSenses` tells you about others:

| Field | Holds |
|---|---|
| `near` | Living mobs of other types, nearest first: at most 8, within 16 blocks or the longer `follow_range` of the type |
| `hurt_by` | The ID of the player or mob that hit this mob in the last 5 seconds |
| `target` | The feet of whom the mob goes for |
| `sees_target` | Whether the mob sees them |

`hurt_by` is about the mob itself. For a pet that fights what attacks its owner, listen to [`orewyn:player/damage`](events.md), whose `attacker_mob` names the mob that hurt a player, and give the ID to the mind of the pet as its target.

## Throw projectiles back

Set `throws_back` to have the mob send projectiles of these types back, as a breeze does. One flies back at half its speed from where it meets the mob, with its look turned by 170 to 190 degrees. The mob is not hit, and no `orewyn:world/projectile-hit` or `orewyn:world/entity-damage` is raised.

```rust,ignore
use orewyn::chunks::mobs::{MobAction, ThrowBack};

// A breeze: every projectile that you list, but no wind charge.
let types = ["arrow", "spectral_arrow", "trident", "snowball", "egg"];
let action = MobAction {
    throws_back: Some(ThrowBack {
        projectiles: types.map(Into::into).into(),
        sound: "entity.breeze.deflect".into(),
    }),
    ..MobAction::facing(senses.yaw)
};
```

- A projectile that you leave out hits as usual.
- `sound` plays where it is thrown back. It is empty for no sound.
- It keeps its owner, so it can hurt the player who shot it.
- A type that is also in [`turns_away`](#turn-projectiles-away) is thrown back.
- The names, the limits and how long the list holds are those of `turns_away`. A sound over 256 bytes is refused too.

## Turn projectiles away

Set `turns_away` to have projectiles of these types do no harm to the mob, as a shut shulker does with arrows in vanilla. An arrow bounces off it. A snowball or a fireball ends on it, and the fireball still explodes. The mob is not hurt, does not flash, and no `orewyn:world/entity-damage` is raised.

```rust,ignore
use orewyn::chunks::mobs::MobAction;

// Shut, it turns arrows and tridents away.
let types = if self.shut {
    vec!["arrow".into(), "spectral_arrow".into(), "trident".into()]
} else {
    Vec::new()
};
let action = MobAction {
    turns_away: Some(types),
    ..MobAction::facing(senses.yaw)
};
```

- A name is the entity type of a projectile, with or without `minecraft:`. An arrow with an effect of a tip is an `arrow`; a `spectral_arrow` is its own type.
- The list holds until you set another. An empty list is none, and `None` changes nothing.
- A mob that rides something or has `NoAI` keeps it too.
- A change counts from the hits after your answer.
- A list with a name that is no projectile, or with more than 64 names, is refused and logged. The rest of your answer applies.
- The list is not saved, so say it again for a mob that loads.

## Items and clicks

`wants` of a `MobType` lists the loose items that its mobs look for. `clicks` lists the items that a player can click them with. Names are `namespace:name`, and each list has at most 64.

| `MobSenses` | Holds |
|---|---|
| `items` | Loose items that the type wants and that can be picked up now, nearest first: at most 8, within 16 blocks |
| `held` | The item and count in the main hand |
| `clicked` | The player and item of a click since the last tick. The item of an empty hand is `minecraft:air` |

| `MobAction` | What happens |
|---|---|
| `take` | The whole stack of the item with this ID goes into the empty main hand. The item must be wanted and within 1 block of the mob's box, and `mob_griefing` must be on. The stack drops for certain when the mob dies, and the mob no longer despawns |
| `throw_item` | The mob throws what its main hand holds toward this point, at 0.3 blocks a tick. Nobody can pick it up for 10 ticks. A `throw_item` happens before a `take` |
| `consumes` | One item of the main hand's stack is used up, as when the mob eats it. Nothing drops, and food effects, sounds and particles are not added. A `consumes` happens after a `throw_item` and before a `take` |
| `keep` | What the main hand holds drops for certain when the mob dies, as what it took, and the mob no longer despawns. Set it while the mob holds an item that you put there with `ctx.equip_any` (`host:entities/any`), such as one from a chest. A mob keeps the chance until it throws the item |
| `answer` | `ClickAnswer::Use` uses up one of the clicked item. `ClickAnswer::Become(item)` turns one into `item`. `ClickAnswer::Give` puts one into the mob's empty main hand. `ClickAnswer::Take` gives the player what the mob holds. Creative mode keeps the item. `None` does nothing |
| `wants` | This mob looks for these items from now on, not for the `wants` of its type. An empty list is none. At most 64. They are not saved |

In `clicks`, `minecraft:air` (`EMPTY_HAND`) is an empty main hand and `*` (`ANY_CLICK`) is every item and the empty hand. A type with `*` takes every click of the main hand, so players cannot ride or feed it by hand.

A click with a listed item goes to your mind and has no other use on the mob. Shears on a leashed mob, a name tag, a spawn egg and a lead still act first. Answer in the same tick that you see `clicked`: the click does not come again.

```rust,ignore
use orewyn::chunks::mobs::{ClickAnswer, MobAction};

// A cow that gives milk for a bucket, and picks up the wheat that its type wants.
let action = MobAction {
    answer: senses.clicked.map(|_| ClickAnswer::Become("minecraft:milk_bucket".into())),
    take: senses.items.first().filter(|_| senses.held.is_none()).map(|i| i.id),
    ..MobAction::facing(senses.yaw)
};
```

### Hand a mob an item

```rust,ignore
use orewyn::chunks::mobs::{ClickAnswer, EMPTY_HAND, MobAction};

// An empty hand takes back what the mob holds, and any item is handed to it.
let answer = senses.clicked.map(|click| match click.item.as_str() {
    EMPTY_HAND => ClickAnswer::Take,
    _ => ClickAnswer::Give,
});
// It looks for more of what it holds.
let held = senses.held.map(|h| h.item.clone());
let action = MobAction {
    answer,
    wants: Some(held.into_iter().collect()),
    ..MobAction::facing(senses.yaw)
};
```

## Allays

An allay flies by the vertical input of its drive, `drive.flight`, as a bee does, and takes no fall damage. Fetching, music and duplicates below are for any type.

## Note blocks and jukeboxes

| `MobSenses` | Holds |
|---|---|
| `note` | The nearest note block that played since the last tick, within 16 blocks (`NOTE_RANGE`) and with no wool between |
| `jukebox` | The nearest jukebox that plays a song now, within 10 blocks (`JUKEBOX_RANGE`) |

The mind decides what the mob does with them. To show one dancing, set the look `dancing`.

## Duplicate

Set `duplicate` to make another mob of this type where this one stands, without a second parent. The type needs a `breeding` rule. Both mobs then rest for its `rest` ticks, and `MobSenses::resting` says so. A baby or a resting mob makes none, so read `resting` before you use up the player's item.

```rust,ignore
use orewyn::chunks::mobs::{ClickAnswer, MobAction};

let shard = senses.clicked.is_some_and(|c| c.item == "minecraft:amethyst_shard");
let dancing = senses.jukebox.is_some();
let duplicate = shard && dancing && !senses.resting;
let action = MobAction {
    duplicate,
    answer: duplicate.then_some(ClickAnswer::Use),
    ..MobAction::facing(senses.yaw)
};
```

## Spawn gear

`gear` of `MobRules` is what a new mob holds and wears. For each slot, the mob gets the first piece that the dice give. `one_in: 1` gives it to all.

```rust,ignore
use orewyn::chunks::mobs::{GearSlot, MobRules, SpawnGear};

let rules = MobRules {
    gear: vec![SpawnGear { slot: GearSlot::MainHand, item: "minecraft:bow".into(), one_in: 1 }],
    ..MobRules::default()
};
```

Mobs of the spawn cycle, new chunks, spawn eggs and spawners get it, and mobs of `/summon` without data. Mobs that a plugin owns do not. The gear drops with the usual chance of 8.5% and is saved.

## Gestures

A gesture is what a client plays once, such as the swing of an attack. It is not a [look](#looks): set `gesture` in the `MobAction` of the tick in which it happens, and leave it `None` after.

```rust,ignore
use orewyn::chunks::mobs::{MobAction, MobGesture};

// An iron golem swings its arm as it hits.
let action = MobAction {
    gesture: hits.then_some(MobGesture::Attack),
    ..MobAction::facing(senses.yaw)
};
```

| `MobGesture` | Types | What clients show |
|---|---|---|
| `Attack` | `iron_golem`, `hoglin`, `zoglin`, `ravager`, `warden` | The swing of an attack and its sound |
| `OfferFlower` | `iron_golem` | A poppy in its hand, for up to 20 seconds |
| `TakeBackFlower` | `iron_golem` | The poppy put away |
| `Stun` | `ravager` | Stunned for 2 seconds |
| `Roar` | `ravager` | A roar. Clients near push their own players away |
| `ShakeTendrils` | `warden` | Shaking tendrils |
| `SonicBoom` | `warden` | A sonic boom |

- A gesture changes nothing in the world. The hit, the damage and the push of other mobs are your mind's to do.
- A client that sees the mob later does not get it.
- A type that does not have the gesture shows nothing, and the instance logs it.

## Looks

`looks` of a `MobAction` changes what clients see of the mob. Set only what changes: a key that you leave out keeps its value. A client that joins later sees the same, and the looks are saved with the mob. A new mob has vanilla's looks for its place until your mind changes them.

```rust,ignore
use orewyn::chunks::mobs::{MobAction, MobLooks};

let looks = MobLooks::default()
    .name("variant", "ashen")
    .name("collar_color", "blue")
    .flag("tamed", true)
    .flag("sitting", true);
let action = MobAction { looks, ..MobAction::facing(senses.yaw) };
```

| Key | Set with | Types and values |
|---|---|---|
| `variant` | `name` | `cat`, `wolf`, `cow`, `pig`, `chicken`, `frog`, `zombie_nautilus`, `axolotl`, `fox`, `llama`, `mooshroom`, `parrot`, `rabbit`, `salmon` |
| `carried_block` | `number` | The block that an `enderman` carries, as a block state ID; 0 for none. An NPC takes it too. It is saved as vanilla's `carriedBlockState`, and a stored one is shown. Picking blocks up and putting them down are yours |
| `angry` | `flag` | An `enderman` with its mouth open |
| `color` | `name` | A dye colour of a `sheep` or `shulker`, or the colour of a `horse` |
| `markings` | `name` | `horse` |
| `collar_color` | `name` | A dye colour, for a `wolf` or `cat` that is `tamed` |
| `pose` | `name` | Any type, such as `standing`, `sleeping`, `sitting` or `croaking`. A model that has no such pose looks as before |
| `state` | `name` | `armadillo`: `idle`, `rolling`, `scared`, `unrolling`. `copper_golem`: `idle`, `getting_item`, `getting_no_item`, `dropping_item`, `dropping_no_item`. `sniffer`: `idling`, `feeling_happy`, `scenting`, `sniffing`, `searching`, `digging`, `rising` |
| `puff_state` | `number` | `pufferfish`: 0 small, 1 half puffed up, 2 puffed up. The mob's box grows with it, to 1.4 and 2 times |
| `attach_face` | `name` | `shulker`: the side of the block that it sits on, `down` (the floor), `up`, `north`, `south`, `west` or `east` |
| `peek` | `number` | `shulker`: how far it is open, 0 (shut) to 100 |
| `weather_state` | `name` | `copper_golem`: `unaffected`, `exposed`, `weathered`, `oxidized` |
| `sitting`, `sleeping` | `flag` | `wolf`, `cat`, `parrot`, `fox`, `panda`; `fox` |
| `crouching`, `interested`, `pouncing`, `faceplanted` | `flag` | `fox`: it crouches, tilts its head, dives in a pounce or sticks head first in the snow. It keeps each one until you set it to `false` |
| `cold` | `flag` | `strider` |
| `angry` | `flag` | `bee`: red eyes, until you set it to `false` |
| `stung` | `flag` | `bee` that has lost its sting |
| `lying` | `flag` | `cat`, stretched out as on a bed |
| `relaxed` | `flag` | `cat`, with its head raised, as beside a sleeping player |
| `active` | `flag` | `creaking` that has noticed a player |
| `crumbling` | `flag` | `creaking` that falls apart |
| `anger` | `number` | `warden`: 0 to 150. Its heart beats faster the angrier it is |
| `tamed` | `flag` | `wolf`, `cat`, `parrot`, `nautilus`, `zombie_nautilus`. It does not give the mob an owner |
| `sheared` | `flag` | `sheep`, `bogged` |
| `charged` | `flag` | `creeper`, `blaze`, `ghast` |
| `pumpkin` | `flag` | `snow_golem` |
| `standing` | `flag` | `polar_bear`, reared up on its hind legs |
| `playing_dead` | `flag` | `axolotl` |
| `resting` | `flag` | `bat`, hanging from a ceiling |
| `dancing` | `flag` | `allay`, `piglin` |
| `aggressive` | `flag` | `zombie`, `husk`, `drowned`, `frostbite`, `zombie_villager`, `zombified_piglin`, `skeleton`, `stray`, `bogged`, `wither_skeleton`, `parched`, `piglin`, `piglin_brute`, `pillager`, `vindicator`, `evoker`, `illusioner`: it raises its arms or weapon. A skeleton or illusioner with a bow in its hand draws it |
| `charging_crossbow` | `flag` | `pillager`, `piglin` |
| `spell` | `name` | `evoker`, `illusioner`: `none`, `summon_vex`, `fangs`, `wololo`, `disappear`, `blindness`. It raises its arms to cast |
| `celebrating` | `flag` | `pillager`, `vindicator`, `evoker`, `illusioner`, `witch`, `ravager` |
| `drinking` | `flag` | `witch` |
| `charging` | `flag` | `vex`. No mind is asked for a vex until providers can fly one ([#2880](https://github.com/orewyn/orewyn/issues/2880)), so only an NPC shows it |
| `rolling`, `sneezing`, `on_back` | `flag` | `panda` |
| `eating` | `flag` | `panda`, chewing what it holds in its main hand |
| `profession`, `villager_type`, `level` | `name`, `name`, `number` | `villager`, `zombie_villager`. Set the three together: one that you leave out becomes `none`, `plains` or 1 |

### Shulkers

Nothing moves a shulker: no gravity, push or hit. Your mind places it with `teleport`, turns it with `attach_face` and opens it with `peek`. Its box reaches out of that side as far as it peeks, a shut one has 20 points of armour, and it sounds as it opens or shuts. When it opens and closes, and what it sits on, are your mind's to choose. Arrows hurt a shut one too: a mind cannot turn them away yet ([#3189](https://github.com/orewyn/orewyn/issues/3189)).

A panda's genes have no key: write `MainGene` and `HiddenGene` into its entity data, and clients see them.

`baby` and `size` are refused, because they change the body. When a type does not have a key, or a key does not take its value, the instance logs it and changes none of the looks of that answer. The rest of the answer applies.

## Spawners

A monster spawner's mob is one of the world's mobs, so your mind moves it. A [plugin runs the spawners](blocks.md#spawners), and you move its mobs in the same way.

## Spawn lists

In a world that moves by `vanilla:physics`, the spawn cycle reads your lists instead of those of the vanilla data. An empty answer means that no mob spawns by itself, but for the [spawn rules](mobs.md) of plugins' own mobs.

```rust,ignore
use orewyn::chunks::mobs::{ListedMob, SpawnList, SpawnPlace};
use orewyn::chunks::spawning::Category;

let husks = SpawnList {
    place: SpawnPlace::Biome("minecraft:plains".into()),
    category: Category::Monster,
    mobs: vec![ListedMob { kind: "husk".into(), weight: 1, group: (4, 4) }],
};
orewyn::mob_provider::spawns(&[husks])
```

- A biome is `namespace:name` or a tag `#namespace:tag`. Lists of one biome and category add up.
- A structure list replaces the biome's list for its category inside the structure, also when it is empty. `within_pieces` holds it to the pieces; otherwise it holds in the box around them.
- The `Creature` list of a biome also gives the herds of its newly generated chunks, with the biome's chance from the data.
- The core keeps the caps, spawn costs, placement rules and despawning of vanilla. The mobs belong to it, as summoned ones do. A type that the data does not know spawns nothing.
- At most 1,024 lists and 16,384 mobs; a weight is 1 to 10,000 and a group is 1 to 16. The instance does not start with an answer outside these bounds.

## Minds

A `MobMind` gets the `MobSenses` of its mob and a `MobWorld` for blocks and paths, and returns a `MobAction`. The minds are in your plugin's memory. After a trap the new copy makes them again from the type and seed of each mob, and the mobs stay where they are.

`MobWorld` answers from the chunks as published, which can be a tick behind what `MobSenses` shows. Blocks also change under a mob. Do not keep a path for as long as the mob walks: find it again now and then, as the strider of `test/plugins/herd` does.

A mind that traps every time is left out: the instance finds it by asking in smaller groups, tries it again after growing waits of up to a minute, and logs an alert. The other mobs go on.
