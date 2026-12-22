# failure

This crate decides what a bullet does in the game. It flies the bullet, works out each hit, breaks the material and records wounds. It holds no global state. Everything random takes a seeded `Rng`, and all transcendental maths goes through `libm`, so native and wasm builds give the same bits.

The physics is game-level. It uses textbook relations tuned to published figures. The [calibration table](#calibration) shows how close each one comes.

Units are metres, kilograms, seconds and radians. Axes are right-handed with Y up.

## Fly a bullet

`Bullet::advance` moves one bullet for one step and returns the straight `Segment` it covered. The core sweeps that segment against the world and calls `hit` when it meets a surface.

```rust
use failure::{hit, Air, Bullet, Exit, Hit, Kind, Material, Outcome, Rng};
use glam::DVec3;

let mut rng = Rng::new(7);
let mut bullet = Bullet::fired(Kind::Nine, DVec3::ZERO, DVec3::X * 360.0, &mut rng);

let step = bullet.advance(1.0 / 6000.0, &Air::default());
assert!(step.to.x > 0.059);

// A 12.5 mm board that fills 0.05 < x < 0.0625.
let probe = |o: DVec3, d: DVec3| {
	let (face, normal) = if d.x > 0.0 { (0.0625, DVec3::X) } else { (0.05, DVec3::NEG_X) };
	(d.x.abs() > 1e-9).then(|| Exit { dist: (face - o.x) / d.x, normal })
};
let struck = Hit::new(DVec3::new(0.05, 0.0, 0.0), DVec3::NEG_X, Material::Drywall);
let r = hit(&bullet, &struck, &probe, &mut rng);

assert!(matches!(r.outcome, Outcome::Through { .. }));
let shape = r.scar.geometry();
assert!(!shape.open.is_empty(), "light passes through the hole");
```

`Kind` covers the 9 mm, the 5.56 mm, the 00 buck pellet, the shotgun wad, and lead and jacket fragments. All of them are the same `Bullet` type, so a fragment flies, hits and wounds like any other bullet. `Bullet::buckshot` returns nine pellets and a wad.

## Resolve a hit

`hit(&Bullet, &Hit, probe, &mut Rng) -> Response` handles every material. For a person, call `wound` instead. For glass, call `hit` for what happens to the bullet and `Pane::strike` for what happens to the pane.

`probe(origin, dir)` answers one question: where does a ray that starts just inside the struck solid leave it? The crate calls it along the path, along the inward normal, and near edges to look for wood that can split.

Fill in these fields of `Hit` when they apply.

- `grain` is the direction of wood fibres, cardboard flutes or cloth warp.
- `cell` is the rectangle of the tile that was struck. Without it, the crate assumes 200 mm tiles.
- `sound` is the strength left, 1 for whole material. For a pane, pass `Pane::soundness()`.
- `bonds` is what a thin coat is stuck to, nearest first. The coats then break as one solid, and `probe` must answer for all of them.
- `edges` is where the face ends in open air within about 8 cm. A break that reaches an edge takes the corner off.
- `arris` is the way a corner runs, when the bullet struck the narrow bevel along it.
- `wrap` is the skin of a sack, when the material is loose stuff inside one.

A `Response` holds everything the caller applies.

| Field | Use |
| --- | --- |
| `outcome` | `Embedded`, `Dropped`, `Through`, `Ricochet` or `Splashed`. `Outcome::code()` gives the event code in the contract. |
| `bullet` | The main body after the hit. Keep flying it after `Through` and `Ricochet`. |
| `fragments` | Lead and jacket pieces, already moving. |
| `impulse`, `at`, `twist` | Apply `impulse` at the point `at`, and `twist` as angular impulse. |
| `energy` | A `Ledger` of where the kinetic energy went. `ring` feeds the sound. |
| `scar` | The permanent mark. |
| `pieces` | Convex chips, splinters and tile parts, ready to become rigid bodies. |
| `grains` | Dust, crumbs, sparks, fibres and mist for the grain pool. |

`impulse` is computed as the bullet's momentum minus the momentum of everything that leaves, so the balance holds to rounding error by construction. `twist` closes the angular momentum the same way.

## Draw a scar

A `Scar` is small and clones with the world. `Scar::geometry()` rebuilds its triangles from the seed. Call it once per scar and cache the result, because it costs up to 1.1 ms.

- Take every outline in `cuts` out of the face it lies on, then draw `mesh` in the gap. Its rim meets the outlines. The entry face comes first, and the far face last when `scar.back` is there. The others are faces round a corner.
- `open` is the clear hole that light passes through. It is empty when nothing passes.
- `mesh.layer` names what each vertex shows: torn paper, crushed powder, bare metal, copper, lead, split wood. `mesh.amount` is the coverage of a smear or a crack. On the edge of a window shard it is how far the glass is crushed.
- `mesh.sky` is the way light still gets to a vertex, as long as the share of it that does. `Mesh::shade` darkens a break that lies close behind another hole.
- `scar.core` is what a shader needs to draw the inside finer than the mesh: the seed, the pit the nose crushed, how much lead and powder there is, and the coats from the face down.

The mesh uses the entry frame, `scar.frame`. Each cut brings its own frame.

## Break a pane

A `Pane` owns one sheet of glass, whole or broken. The core calls `strike` when something breaks through and `step` on every tick after that. Both return a `Shed` with the shards that came free, as `Freed { id, shard, pos, rot, vel, ang }`, and loose grains.

Tempered glass stores 220 J/m² at 10 mm and 100 MPa of surface compression. That energy pays for dice 8.0 mm wide. `strike` fixes the whole pattern, and the crack front then runs over it at 1500 m/s, so it takes about 1 ms to cross a pane. Use `Pane::arrival(p)` to draw the front at any playback speed.

The broken pane does not fall at once. Its dice lock together and take up slightly more room than whole glass, so the channel squeezes the pane and it bows. The lock wears off, joints begin to hinge, and the pane comes down from wherever it loses support. For a 2.0 × 2.4 m pane over ten seeds, 5 % had gone by 0.5 to 0.8 s and 95 % by 1.0 to 1.15 s. About 95 of the 730 clumps stay in the channel.

Annealed glass uses the same state with other shards. Radial cracks run first, concentric ones join them, and the glass at the hole chips out. The hole opens out like a cone on the side the bullet left by (`Dice::way`). The rest of the pane usually stands.

Treat standing shards as static. A shard needs a rigid body only after it appears in `Shed::freed`. A pane that reports `settled()` costs nothing.

### Why 730 clumps

A 2.0 × 2.4 m pane holds about 80 000 dice. That is far too many bodies, so the pane comes apart in clumps of about 110 dice, with each outline following the edges of the dice.

Measured over ten seeds each, the choice of `PaneSpec::clump` looks like this.

| Width | Clumps | Grains | Half has gone at | `strike` |
| --- | --- | --- | --- | --- |
| 60 mm | 1440 | 6600 | 0.84 s | 5 to 8 ms |
| 85 mm | 730 | 3200 | 0.92 s | 2 to 3 ms |
| 130 mm | 320 | 1300 | 1.14 s | 0.7 ms |

At 130 mm the falling pieces look like flat plates. At 60 mm and 85 mm the fall looks alike, and 85 mm needs half the bodies, so 85 mm is the default. The gallery sheet `clumps` shows the three side by side. A clump that lands breaks again. `Shard::shatter` splits it into at most 2 smaller ones and 14 grains.

Lower `clump` for finer rubble or raise it to save bodies. The dice pattern does not change with it, because `Dice::site(i, j)` is a function of position that a shader can evaluate.

## Wound a person

`wound(&Bullet, &Hit, &Site, probe, &mut Rng) -> (Response, Wound)` follows the bullet through one of the 22 body segments. Build one `Anatomy` for each person with `Anatomy::new(joints, tips, boxes)` from `spec/people/<id>.json`. `Anatomy::standard()` is an 82 kg adult for tests.

The `Response` applies like any other. The `Wound` lists tissues crossed with the energy left in each, bones struck or broken, vital parts, `Bleeding`, blood flow, and an `Effect` for every weakened muscle group. Multiply that group's peak torque by `(1 - loss) * (1 - shock * exp(-t / 30))`, with `t` in seconds.

If the bullet leaves into a neighbouring segment, call `wound` again with `from_inside` set. When armour stops a bullet, pass the energy that reached the body to `blunt`.

## Calibration

`cargo test --test calibration -- --nocapture` prints this table and fails if a value leaves its accepted band.

| Case | Model | Published | Source |
| --- | --- | --- | --- |
| 9 mm in 10 % gelatin, energy in the first 15 cm | 207 J | 233 J | [Gaylord 2013][gaylord] |
| 9 mm in gelatin, peak retarding force | 2590 N | 2100 N | [Gaylord 2013][gaylord] |
| 9 mm in gelatin, depth | 70 cm | 62 cm in clear gel, 81 cm at 366 m/s | [Firearms News][fn], [Fackler, quoted][fackler] |
| 9 mm through 23 cm of gelatin, deflection | 6.3° | 5.7 to 7.4° | [Kerkhoff 2023][kerk23] |
| 5.56 mm in gelatin, depth of the nose | 38 cm | 33 to 37 cm | [AR15.com][ar15] |
| 5.56 mm in gelatin, break-up depth | 15 cm | 10 to 18 cm | [AR15.com][ar15] |
| 00 buck in gelatin, depth | 48 cm | 43 to 46 cm | [Ballistic Products][bpi], [TTAG][ttagbuck] |
| 9 mm in pine, depth | 17.6 cm | 17 to 19 cm | informal tests on stacked studs |
| 5.56 mm in softwood, depth | 31 cm | just passes 24.8 cm | [Lo Ricco 2023][loricco] |
| 9 mm through one 12.7 mm drywall, speed lost | 14.6 m/s | 12 to 15 m/s | [AFTE][afte] |
| 9 mm in 9.5 mm drywall, sheets passed | 17.7 | 22 | [TTAG][ttag] |
| 9 mm through a house wall, speed lost | 12.1 % | 10.6 to 11.0 % | [Schiefke 1997][schiefke] |
| 9 mm on 20 mm concrete | passes | passes | [Jamnam 2020][jamnam] |
| 9 mm on 30 mm concrete | stops | stops, back cracked | [Jamnam 2020][jamnam] |
| 9 mm on thick concrete, crater depth | 16 mm | under 20 mm | [Jamnam 2020][jamnam] |
| 9 mm on thick concrete, crater width | 39 mm | 25 to 45 mm | [Jamnam 2020][jamnam], read from photographs |
| 5.56 mm in 90 mm clay brick, hole depth | 40 mm | 45 mm | [Kashuba 2002][kashuba] |
| 5.56 mm on brick, chip width | 73 mm | 85 × 45 mm | [Kashuba 2002][kashuba] |
| 9 mm on 1 mm steel, limit speed | 98 m/s | 97 m/s | [Uludag University][uludag] |
| 9 mm on 2 mm steel, limit speed | 338 m/s | 332 m/s | [Uludag University][uludag], [JEASD][jeasd] |
| 9 mm at 360 m/s on 3, 6 and 10 mm steel | stops | none found for this load | follows from the 2 mm limit |
| Critical angle, 9 mm on heavy steel | 15.0° | about 15° | [Diaczuk 2015][diaczuk] |
| Critical angle, 9 mm on concrete | 15.0° | about 15° | [Diaczuk 2015][diaczuk] |
| Critical angle, 9 mm on drywall | 7.5° | 7 to 8° | [Diaczuk 2015][diaczuk] |
| Critical angle, 9 mm on car sheet steel | 5.8° | 5 to 6° | [Diaczuk 2015][diaczuk] |
| Critical angle, 9 mm on float glass | 15.8° | 15.8° | [Mattijssen 2016][matt] |
| Critical angle, 9 mm on plywood | 16.0° | 14 to 18° | [Kent, boards][kentwood] |
| Critical angle, 9 mm on pine | 16.0° | about 16° for this density | [Kerkhoff 2015][kerk15] |
| Critical angle, 9 mm on tile | 16.0° | 14.8 to 16.6° | [Kent, tiles][kenttile] |
| 9 mm on glass at 10°, leaves at | 5.9° | 8°, lower than it arrived | [AAFS 2017][aafs] |
| 9 mm on pine at 9°, leaves at | 13.1° | higher than it arrived | qualitative, from L. Haag's ricochet work |
| 9 mm, least speed to break skin | 52 m/s | 38 to 62 m/s marks it, about 70 m/s enters | [DiMaio 1982][dimaio] |
| 00 buck, least speed to break skin | 72 m/s | about 70 m/s | [DiMaio 1982][dimaio] |
| 9 mm on a level II vest, limit speed | 476 m/s | above the 398 m/s rating | NIJ 0101.06 |
| 5.56 mm on the same vest | passes | passes | soft armour is not rated for rifles |
| Tempered 10 mm glass, dice per 50 × 50 mm | 42 | 40 or more | [EN 12150, in GGF 4.4][ggf] |
| Tempered glass, crack front | 1500 m/s | about 1500 m/s | [Nielsen][nielsen] |

Four sources are weaker than the rest. AR15.com, Ballistic Products and TTAG are hobby or trade tests. The DiMaio, AR15.com and TTAG buckshot figures come from abstracts and search extracts, not the full texts. The NIJ rating is from memory.

These values have no published figure behind them: the energy to break each bone, every tissue medium except muscle, the bleeding rates, the share of muscle lost, the 0.3 % swelling of a broken pane, and the grip of its joints and channel. They were chosen to look right.

## Cost

`cargo run --release --example cost` prints these figures. The table gives medians in microseconds, measured natively on one core of a shared machine at load 2.

| Call | µs |
| --- | --- |
| `Bullet::advance`, one step | 0.07 |
| `hit` on steel, aluminium, cardboard, cloth, Kevlar | 2 to 5 |
| `hit` on mineral wool | 11 |
| `hit` on polymer | 26 |
| `hit` on pine and plywood | 33 to 34 |
| `hit` on drywall and window glass | 65 to 76 |
| `hit` on tile, brick and concrete | 109 to 134 |
| `hit` on plaster | 196 |
| `Scar::geometry` | 70 to 1121, up to half of it `Mesh::open_sky` |
| `wound`, chest | 7 |
| Tempered pane 2.0 × 2.4 m, `strike` | 1870 |
| Tempered pane, `step` while it breaks and falls | 21 |
| Tempered pane, clone | 28 |
| `Shard::mesh`, one tempered clump | 247 |
| `Shard::shatter`, one tempered clump | 1.4 |
| Annealed pane, `strike` | 132 |
| Annealed pane, `step` | 1.6 |

A whole or settled pane costs nothing to step. Meshing all 730 clumps at once would take 180 ms, so spread it over the hang time or draw standing clumps with a shader from `Dice`.

## Check it

- `cargo test` covers momentum, angular momentum, energy, determinism, panes, wounds and calibration.
- `./check_wasm.sh` compares a digest of many hits, panes and wounds between native and wasm.
- `cargo run --release --example gallery -- /tmp/failure` renders every material to PNG. Add names such as `drywall tempered` to render only those.

## Known gaps

- Dust comes as about 20 round puffs for each hit. The renderer has to turn them into smoke.
- Wound tracks are straight lines. A bullet deflects only when it leaves the segment.
- Clumps in a hanging pane shift but do not rotate until they fall.
- A tile's mortar bed shows slight folds, and a tile that has come loose can poke through it at the back.
- The rubber scar is a plain closed slit, hard to read on dark rubber.
- Drywall stops the 9 mm about four sheets too soon.

[gaylord]: https://arxiv.org/pdf/1305.5215
[fn]: https://www.firearmsnews.com/editorial/bullet-barrier-test/471127
[fackler]: https://www.ammoland.com/2022/05/inexpensive-method-testing-bullet-penetration/
[kerk23]: https://boris.unibe.ch/181953
[ar15]: https://AR15.com/ammo-oracle/terminal-performance/m193orm855.html?m=terminal
[bpi]: https://www.ballisticproducts.com/images/BPI_Ballistic_Report.pdf
[ttagbuck]: https://thetruthaboutguns.com/shotgun-penetration-with-various-rounds
[loricco]: https://doi.org/10.52202/069179-0010
[afte]: https://afte.org/?p=15592
[ttag]: https://www.thetruthaboutguns.com/ammunition-test-9mm-drywall-penetration-part-1/amp/
[schiefke]: https://publications.gc.ca/collections/collection_2008/ps-sp/PS63-2-1998-11E.pdf
[jamnam]: https://doi.org/10.1016/j.cscm.2020.e00360
[kashuba]: https://publications.gc.ca/collections/collection_2008/ps-sp/PS63-2-2002-3E.pdf
[uludag]: https://avesis.uludag.edu.tr/yayin/a667c349-9999-4cd8-9bf1-1fd9d0893e4f/experimental-investigations-on-the-ballistic-impact-performances-of-cold-rolled-sheet-metals
[jeasd]: https://jeasd.uomustansiriyah.edu.iq/index.php/jeasd/article/download/2782/1747/13496
[diaczuk]: https://www.aafs.org/sites/default/files/media/documents/AAFS-2015-B120.pdf
[matt]: https://zendy.io/title/10.1111/1556-4029.13201
[kentwood]: https://kar.kent.ac.uk/110607/
[kerk15]: https://zendy.io/title/10.1111/1556-4029.12738
[kenttile]: https://kar.kent.ac.uk/99503
[aafs]: https://aafs.org/sites/default/files/media/documents/AAFS-2017-B39.pdf
[dimaio]: https://store.astm.org/jfs12207j.html
[ggf]: https://cdn.shopify.com/s/files/1/0622/2749/files/GGF_Standard_Data_Sheet_4.4.pdf
[nielsen]: https://arxiv.org/abs/2110.09293
