# Soft: cloth that swings and flesh that gives

Caches: `people pistol render`. Paths: a new module of your own (`sim/src/soft/` or `web/src/render/soft/`, your choice, argued in its README), its hooks in `web/src/render/people.ts` and the skin and cloth shaders. The meshes belong to "Finish the people's look": ask it for what you need in the files (weights, stiffness, masks) and agree on the format early.

A fresh reviewer of the slow-motion pistol film said: "The hands are rigid wax. The gun drives back about 40 px while the back of the hand moves about 14 px. The frame's tang sinks into the hand and the skin does not bunch, dent or ripple." And: "The sleeves are moulded shells. The creases are the same at 1200 and 1276 ms, so recoil never moves the cloth" (`/mnt/project-files/review/r1/port/slip.png`, `hand0.png`, `sleeve.png`).

1. **Hands on a gun.** The skin meets the gun where the simulated hand holds it. No finger passes through metal: one fingertip now pokes through the right side of the frame above the trigger finger (`finger.png`; find out which finger and why, together with "Put the pistol in simulated hands"). Pads flatten against the grip, the web of the hand bulges under the tang, and a wave of flesh runs to the wrist after the shot and dies within about 60 ms.
2. **Loose cloth.** Hems, sleeves, shirt fronts, jackets and trouser legs lag, swing, slap and settle: recoil shakes a sleeve, a fall throws a hem up, a body on the floor lets its shirt drape. Wrinkles form where cloth is slack and vanish where it is tight. The skinned mesh is the rest shape; real dynamics on a coarse cage or on the mesh itself, colliding with the body.
3. **Flesh.** Cheeks, belly, thighs and forearms shake a little under a knock or a hard step, damped within a tenth of a second. Never jelly.
4. It must obey the game's clock: 1/100 speed, single step, and a rewind that shows the same thing twice. Up to ten people; at most 2 ms a picture on a laptop in total, less when nobody moves. Sleep when still.

Captures: `cd web && node tools/capture.mjs takes/port.mjs OUT n=2` (1 ms steps while the gun works), `takes/shove.mjs`, `takes/panic.mjs`. Compare with real high-speed film of hands and sleeves under recoil.
