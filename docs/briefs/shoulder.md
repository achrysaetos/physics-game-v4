# The shoulder hit: one moment people believe

Everyone who works on bodies, hands, hits or the picture works on this moment first. It is the second paragraph of `docs/BRIEF.md`.
Cal agreed to this on 2026-12-22: **we direct what a person wants and how much strength they have, and the simulation alone makes the motion.**

So this page never says where a limb is at a time. It says what he is trying to do, what he can still do, and what he notices. No clips, no
stored reactions, no pose that is reached because the page says so. If two hits begin to look the same, that is a fault, however good each looks.

## The stage

`web/takes/shoulder.mjs`: he stands between the bench and the east wall, 9 m from the gun, and backs away from it. The shooter puts one round
into his left shoulder while a foot is in the air. The bench is 0.5 m to his left, the open box of screws on its edge half a step behind him, the wall 1.8 m
behind him. (He used to stand a quarter of a metre further back, and by the time he reached the bench he was past the box.)

    cd web && node tools/capture.mjs takes/shoulder.mjs OUT fps=30                             # the film
    node tools/capture.mjs takes/shoulder.mjs OUT only=sheet sheet=6x4 size=640x360           # a look in 70 seconds
    ... t=2.05   dz=0.08   dy=-0.1   back=0   side=1   slow=0.1                                # another step, another hit, another side

The pistol in the shooter's hands lands up to 15 cm off at this range, so by default the round leaves the muzzle on a line that is known to be true.
`sure=0` leaves it to the hands. Always check that there is a wound before you judge what he does.

    cd sim && cargo run --profile quick --example scene OUT.jpg 9 take=TAKE.json follow=1 from=2.3    # the same take without a browser, in seconds

`TAKE.json` is what the take's function returns. `audit=1` prints how he falls, when the hand is on the wound, shoes and elbows that hang in the air. `limbs=1`, `legs=1` and `arms=1` print what each joint is told and what it does.

## The beats

Times are from the bullet. They are when a wish or a loss begins, with a spread of about a third from one person and one shot to the next.

| When | He notices | He wants | He can |
|---|---|---|---|
| before | the gun on him | distance, eyes on the gun, hands half up | everything |
| 0 | nothing | the same step he was in | the left shoulder's muscles are cut: raising and turning the arm 0.1 to 0.3 of full, elbow 0.6, hand 0.7 |
| 0.03 to 0.15 s | the bang and the blow, not yet pain | nothing. Reflex: lids shut, neck and trunk bend, drawn towards the hurt side, elbows bend, the step in the air stops short | the knee that carries him yields: 0.1 to 0.3 for 0.3 to 0.55 s, and is drawn into a bend. The other one holds 0.3 to 0.85, more if he stood on both. At 0.6 to 0.75 the learned body does not notice |
| 0.12 to 0.5 s | his weight is already past his feet | a foot under it, now. It goes where he is falling, to the struck side for 0.7 s and only then to the wall, and it comes late. At most 1.5 m/s: asked for more he leaps | the learned body steps by itself. Steps laid down for him made him fall earlier |
| 0.25 to 0.9 s | still falling | something to hold. A hand that would go to the wound goes for the bench if he is still going over. He does not look first, so what lies there goes with it | right arm full, left hand only closes on what it touches |
| 0.5 to 2.2 s | pain, the arm that does not answer | hold the shoulder. Get away from the gun and get small | breath stops for a moment, then short |
| 1 to 3 s | something solid behind him | to stay up at first. When the back has the wall: down, with the wall taking his weight | knees 1.0 down to 0.40 to 0.75 over 0.7 to 1.6 s, and he sinks at 0.2 to 0.6 m/s. In two of three hits they give, after about 2.6 s. He lets himself down, he does not drop |
| 3 to 6 s | he sits, one side lower | hand pressed on the wound, eyes to the shooter, to the hand, back. A heel tries to push him up the wall and slips | trunk 0.5, right arm holds him or the wound, not both for long |
| 5 to 10 s | getting cold, tired | to stay sitting | trunk and propping arm fade to 0.1 in 1 to 2 s, not at the same time. The arm goes first, the rest of him follows |
| after | | nothing that shows but breath | he lies heavy, the way he landed |

What decides the outcome is where the weight was. The same rules must also give: he catches himself on the bench and stays up, holding the
shoulder, as about one in five does. He misses it and goes past on his side. He sits down hard in the open. He makes it to the wall on his feet and slides down it.

## Never

* Pushed back by the bullet. It carries 2.7 N·s, about 3 cm/s for him.
* Arms thrown out or floating, a hand that arrives at the wound as if on rails, both arms doing the same.
* Falling like a plank with straight knees, or a leg that points at the ceiling.
* Frozen in a half crouch. Standing and turning his back as if nothing happened.
* A face that says fear when it should say surprise, then pain.
* Moving by himself once he is out.
* Sliding feet, floating contacts, a hand inside the bench or the wall.

## How it is judged

1. **By eye.** Someone who has not seen it before gets five takes (`t` 1.90, 2.00, 2.10, `dz=0.08`, `back=0`) at real speed, twice, with sound,
   next to real footage of people who trip, faint, are knocked down or slip against a wall. Two questions: when do you stop believing it, and what did it?
2. **Different every time.** No two of the five may be told apart only by their numbers. Lay the five hip paths over each other: they must part within a second.
3. **Safety check.** Feet slide less than 2 cm while they carry weight, nothing sinks in more than 5 mm, nobody speeds up without a push, and it plays the same when rewound.

## Who does what

* **Make people react to hits** owns the moment: the wishes and the strengths in the table, the hand that picks between bench and wound, the slide down
  the wall, the arm that gives, the face, the blood. Posts a new sheet of the five takes after every real change.
* **Teach bodies to keep their balance**: the late step with the trunk already folded and one arm out of use, knees that bend on the way down, sitting down
  against a wall, landing on a hip or a side with the head kept off the floor, and getting up again for those who can.
* **Teach balance from tracked motion**: backing away and turning under fire without falling, walking with a hand on the shoulder, the player's own walk.
* **Put the pistol in simulated hands**: the shooter's side of it. One hand on the pistol grip that looks alive, then the hand that slaps down on the bench edge and drags.
* **Make the picture photorealistic**: this corner in this light, from both sides, at the distance the player sees it, and skin, cloth and wood that hold up there.
* The lead: the stage, merging, the five takes with fresh eyes, and saying what is next.
