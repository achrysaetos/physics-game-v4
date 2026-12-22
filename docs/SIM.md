# Core simulation design

Custom rigid-body world in Rust, f64 throughout, glam types re-exported by `parry3d-f64` (used for shapes, manifolds, casts; never for dynamics). `World: Clone`. Same source builds native (tests, training, captures) and wasm32 (game). `enhanced-determinism` on.

## Step

`DT = 1/6000 s` per base step. A schedule keyed on the step counter decides what else runs:

| Work | Default rate |
|---|---|
| joints, contacts, muscles' torque rows, integration | every base step |
| gun mechanism inner steps | 4 to 8 per base step while anything in the gun moves |
| broad and narrow phase | every 10 base steps, sooner for fast small bodies |
| cylinder/cartridge against flat faces | contact point recomputed every base step, analytic |
| activation dynamics, fatigue, reflex loops | 1 kHz |
| policy (deliberate and balance control) | 50 Hz per person, phase-staggered |
| sleep test | 50 Hz |

Training may run the same world at a lower base rate (about 1500 Hz), so every constraint is parameterised in hertz, damping ratio or physical stiffness, never in per-step gains.

## Solver

Substepped soft-constraint sequential impulses in maximal coordinates (Catto "solver2d soft step", Macklin "small steps"): integrate velocity, warm start, one pass over joints then contacts with soft bias, integrate position.

- **Contacts** are springs with real compliance: `k = min(k_material, m_eff (2 pi f)^2)`, damping from the restitution of the pair. Speculative when separated. Manifold anchors are local to both bodies, so separation is updated every step without new collision queries.
- **Friction** is a Coulomb cone with a tangential bristle: each contact point stores its elastic tangential offset, carried across manifold updates by feature id. Below the cone it holds position exactly, so planted feet and resting bodies do not creep. Rolling and spinning resistance per material pair.
- **Joints**: 3-row point block (soft, high hertz), angular rows for swing-twist limits (elliptic cone plus twist range, soft ramp near the end), and a 3-axis motor row block that carries muscle torque with separate positive and negative limits.
- **Grips and hand holds**: 6-row weld with a force and torque budget set by grip strength. When the demand exceeds the budget it slips.
- Islands sleep. A sleeping island costs nothing per step. Waking needs a real impulse.

## Bodies

A `Body` frame sits at the centre of mass; the authoring frame is a fixed offset. Inertia is a full symmetric 3×3 in body axes.

## Persistence

Snapshots are `World` clones once per second for the last ten seconds plus the input log. Replays re-simulate.

## Outdoors

`World::out` is `Some` when the statics reach past the shop (`out.rs`). Everything below hangs on it, so the shop alone runs bit for bit as it did before there was a street. `World::outside(p)` gives it only for points beyond the shop's walls.

- **Ground** is a map of heights in cells of 0.25 m, read off the statics once. `World::under` and `person::ground_at` give the exact height under a point. Hands, feet, litter and flight ask one of the three and never assume 0.
- **Slabs.** Hulls meet a tilted slab (`Collider::slab`) on one face, with up to eight points, as they meet a box. The general routine gave one or two points, and toes sank 30 mm into the road.
- **Breeze** is a flow field solved once around the houses, 0.6 m/s down the street, with slow gusts. Smoke banks and specks drift on it. Smoke thins out instead of going to the shop's air grid.
- **Grids.** `grid.rs` sorts colliders into the shop's own lattice or a wider one of the street. `World::ray` walks them.
- **Flight.** `escape.rs` plans in the shop as before. Outdoors it plans in a window of 20 m around the person, over steps of up to 70 mm.
- **The edge.** `lost` takes away what falls below the pit. People stop short of ground that is missing or 0.35 m lower.

`tests/outdoors.rs` checks all of it in under a minute. `examples/street.rs` measures it: `walk`, `falls`, `flee`, `break`, `fetch`, `smoke`, `speed`, `map`, `what`.
