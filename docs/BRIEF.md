# Build a gun and human physics sandbox

This is the brief, word for word, from the person this is built for.

Build a photorealistic 3D shooting sandbox set in the present day. It has two systems, gun simulation and human ragdoll physics, and it should take both further than any shipped game. Treat Receiver 2 as the bar for gun mechanics, and Max Payne 3 and Red Dead Redemption 2 as the bar for bodies. Match them, then find the places where they cheat and simulate those too. When depth and features compete, choose depth. Add nothing new while something already on screen still looks fake.

## The moment to build toward

The trigger breaks. For a few milliseconds the flash throws every shadow in the room against the walls. The slide slams back, a hot case spins off to the right, and the muzzle climbs. Ten meters away a man folds around his left shoulder before he knows he has been hit. His weight is already past his feet. He throws a step out to catch it, catches most of it, clips the workbench and pulls a box of screws down with him. He ends up half sitting against the wall. Then his arm slips and the rest of him follows. The echo dies. Dust is still falling through the sunlight, and back by the shooter's feet the case is still rolling.

Nobody animated any of that. One physics simulation produced all of it from a single trigger pull.

## Rules for the whole simulation

* The shooter, gun, bullets, cases, glass, furniture and people share one world and exchange real impulses. The impulse that throws the bullet is the same impulse that kicks the gun.
* Use true scale and real units, with gravity at 9.81 m/s². Falls that look floaty usually come from a scale error.
* No animation clip, mocap playback, hit-reaction library or death animation may move a body or a gun on screen. Motion data is fine for training or tuning a controller.
* Simulate people from the moment they appear. Standing still is work their muscles are doing, so a character never switches into a ragdoll.
* Weight must never become input lag. Input takes effect on the next frame, and the weight shows in how the gun and body move after that.
* Nothing despawns until I reset the room. Cases, magazines, bullet holes, broken glass and bodies stay where they come to rest.

## The guns

Build three, because each one cycles differently: a recoil-operated 9 mm pistol, a gas-operated carbine and a pump shotgun. Finish the pistol to final quality before starting the others.

* Simulate every working part with its own mass, travel and spring force. That includes the trigger, hammer or striker, slide or bolt, extractor, ejector, magazine follower and each individual round. The time the action takes to cycle sets the rate of fire. Use no timers.
* Run those parts in a solver at several kilohertz that exchanges impulses with the main simulation. At 1/100 speed, one frame at 60 fps covers about 0.17 ms, so a slide faked with a curve will be obvious.
* The person holding the gun is one of the simulated people. Recoil goes through wrists, elbows, shoulders and hips. The muzzle climbs because the bore sits above the grip, and the sights come back only when muscles bring them back. A second shot fired too early starts from wherever the gun has ended up. A loose grip can rob the slide of enough energy to cause a jam.
* Weight shows in handling. Swing the carbine and the muzzle lags, overshoots and settles. The gun gets lighter as the magazine empties. The barrel catches on door frames. A dropped pistol hits concrete like a kilogram of steel and skids.
* Reloads are hands moving objects. The old magazine drops under its own weight, the new one has to line up and seat, and a round reaches the chamber because the slide stripped it off the top. The shotgun cycles only when the off hand works the pump.
* Each ejected case is its own body, with spin, heat, a thread of smoke and a different ring on concrete, wood and tile. It rolls until friction stops it.
* No two muzzle flashes match. Each one lights the room and casts shadows for a few milliseconds. The blast lifts dust off the floor and shoves aside the smoke already hanging in the air.

## Bullets and what they hit

* Every bullet has mass, speed, drag and drop. Sweep it through the world so it can never skip a thin wall. Use no hitscan.
* The material, its thickness, the angle and the remaining energy decide what happens next. The bullet stops, slows and passes through, tumbles, breaks up or skips off. Whatever comes out the far side keeps going and can still hit someone.
* Each material fails in its own way. Drywall puffs and leaves a hole that light shines through. Concrete throws chips and dust. Tempered glass crazes, hangs for an instant, then drops. Steel rings and keeps the dent. Wood splinters along the grain.

## The people

* Model adults of different heights and builds, with anatomical joint limits, a spine that bends in several places, and segment masses from published body data. They should fall differently because they are built differently.
* Muscles are joint torques with limits. They tire, weaken when injured and respond late. Reflexes take tens of milliseconds, balance corrections about a tenth of a second, and deliberate actions about a fifth. Keep those delays, because a body that responds instantly looks like a robot.
* Solve balance continuously. People sway at the ankles, bend at the hips, throw a step, windmill and grab whatever is in reach. When that fails they protect their head and fall. Walking, turning and stopping come from the same controller, with feet that carry weight and never slide.
* Give each person a few drives, such as staying upright, shielding what hurts and getting away from the noise. Their behavior comes from those drives acting on a body with limits.
* Bullets do not throw people. A 9 mm round has only enough momentum to move an adult at about 4 cm/s, so the violence of a hit has to come from the body's own reaction.
* Where the round lands, how much energy it delivers and what that limb was doing decide what fails. A hit to a planted thigh drops that side at once. The same hit on a swinging leg ruins the next step. A hit hand lets go. Body armor can stop the round and still knock the breath out.
* People collapse as their muscles lose strength. Sometimes that takes several seconds, with knees folding, a hand dragging down the wall and an attempt to crawl. Sometimes it is instant, and the body drops straight down in under a second. Either way it comes to rest heavy and still, shaped to whatever it landed on. Drag it by the wrist and the arm pulls straight, the shoulder rolls and the hips follow last.
* Blood soaks into cloth, runs downhill and smears where a body slides. Keep wounds small and believable.

## The room

Build one space the size of a small shop, halfway through a renovation, with late afternoon sun coming through dusty front windows. Keep it that small and make every part of it real. Everything in it should test something: drywall on open studs, a concrete column, a glass partition, a steel door, a tiled wall, a wooden workbench covered in loose hardware, and a short stair with a railing.

* Use physically based materials, with licensed scans wherever a scan beats what you can generate. Light the room with real brightness values, bounced light, contact shadows, accurate reflections and dust that shows in the sunbeams.
* No capsules, plain boxes or flat gray may appear on screen. That includes the hands, the clothes and the inside of the walls.

## Camera and controls

* Use an elevated isometric-style camera with a long lens. It orbits 360 degrees, tilts, and zooms from the whole room down to the ejection port. Walls that block the view cut away for the eye but still stop bullets, bodies, light and sound.
* The cursor picks the exact 3D point under it, such as a hand, a knee or the gap between two studs. The shooter swings the gun toward that point. The bullet goes where the barrel is pointing at that instant, even if that is the door frame.
* I can walk, crouch, aim, fire, reload and drop the gun. A hand tool lets me shove, drag and drop people and objects.
* Time runs from full speed down to 1/100, with single step and a rewind that replays the last ten seconds from any angle. Sound slows with the picture.
* Show no HUD. One key overlays the physics, including center of mass, support area, joint torques, contact forces and bullet paths.
* Keep camera shake small. Light, sound and moving bodies should carry the force.

## Sound

Give sound as much work as the image. Build each shot from the blast, the action, the case, the impact and an echo computed from the room's real size and materials. Drive footsteps, cloth and bodies hitting concrete from contact forces in the simulation, and breathing from effort and injury. No two shots should sound identical. The first one should make me flinch.

## How to work

1. Pick the engine that can reach the highest quality and that you can build, run and watch in this environment. Before you commit, prove it on the hardest part, a person who can stand, take a shove and catch their balance.
2. Build the capture tools next. You need deterministic replays, video, frame sequences 1 ms apart and audio recordings, all without a person at the keyboard.
3. Take one pistol, one person and one wall to final quality before adding a second of anything.
4. Launch as many agents as you need. Split the work into gun mechanics, ballistics and materials, body and balance control, rendering, sound, the room, and testing. One lead owns the shared simulation and merges everything into it.
5. Judge the captures, never the code. Compare them with real reference, such as high-speed footage of guns cycling, lab footage of people being pushed off balance, and stunt falls.
6. After each round, give the captures and this brief to new agents who wrote none of it. Ask each for the most obviously fake thing they can find. Fix the worst one at its cause, capture again and repeat.

The first version that works is the start of the job. Stop only when three new reviewers in a row find nothing a player would notice, every test below passes, and you cannot name a change that would make any part better.

## Tests to pass

1. Fire a full magazine at 1/100 speed with the camera on the ejection port. Every movement has a visible cause. After the last round the slide locks open because the empty magazine pushed the catch up.
2. Fire the same shot into the same stance twice and get the same result. Move the aim by a hand's width and get a visibly different fall.
3. Shove a standing person harder each time. They sway, bend at the hips, take one step, take several, then fall, with no visible switch between those responses.
4. Drop a body down the stairs, over the railing and onto another body. It settles within a few seconds and stays still. Nothing jitters and no limb passes through anything.
5. Shoot someone through drywall. The hole, the dust, the light coming through and the weaker hit on the far side all match one bullet's path.
6. Turn the picture off. The sound alone tells you which gun fired, how big the room is and what the bullet hit.
7. Leave ten bodies and five hundred cases on the floor and hold 60 fps.

Any of these means the build has failed: sliding feet, floaty falls, bodies thrown by bullets, the same reaction to two different hits, a repeated gunshot sound, a flash that looks like a flat sprite, or anything that pops or vanishes.

When you finish, tell me how to run it, show me the captures you judged it by, and list anything that still falls short.
