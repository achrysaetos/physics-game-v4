# The shop

A half-renovated shop, a gun, and people who balance on their own muscles. One simulation moves everything: the parts inside the gun, the bullet, the case, the glass, the furniture and the bodies. No animation clip plays anywhere.

[![A man backs away from the gun and is hit in the shoulder](docs/media/shoulder-hit.gif)](docs/media/shoulder-hit.mp4)

*One trigger pull, ten metres away. Click a moving picture for its film, most of them with sound; GitHub may want to download it before it plays. All of them were made with the current build.*

It can be played, but it is not finished. [What falls short](#what-falls-short) says where.

![The whole room](docs/media/room.jpg)

## Run it

Node 20 or newer, and a browser with WebGL2 (Chrome, Edge or Safari on a Mac).

```sh
cd web
npm install
npm run build
npm run preview    # then open the address it prints
```

`npm run dev` does the same without the build, for working on it. The first start loads about 130 MB from your own disk; on an M1 MacBook Air it took about 25 seconds.

If you have the packed build (`shop-5.zip`) instead, unzip it, open a terminal in the folder `shop-5` and run `bash play.sh`. The `bash` in front is needed.

## Play it

| | |
|---|---|
| W A S D | walk; Shift to hurry, C to crouch |
| Pointer, click | aim at that exact point, fire |
| R, G | reload or clear a jam; drop the gun or pick the nearest one up |
| F and drag | take hold of a person or a thing by the point under the pointer and pull; Shift lifts |
| V | push what is under the pointer; the longer you hold it, the harder |
| Right drag, or two fingers | turn and tilt the view |
| Wheel, or pinch | zoom to the point under the pointer, from the whole room to the ejection port |
| Middle drag, or Shift with either | move the view |
| Space | hold time, and let it go |
| Comma, full stop | one picture back or on while time is held; slower or faster while it runs |
| 1 to 7 | full speed down to a hundredth |
| Left, right | wind the last ten seconds back and forth, Shift quicker; Space then plays from there, and whatever you do starts a new story |
| O | show the forces |
| N | reset the room |
| H | the list of keys |

## What it can do

The [brief](docs/BRIEF.md) sets seven tests. This is how the build stands against them.

### 1. A magazine at 1/100 speed, seen from the ejection port

[![The slide opens, throws the case and stays open after the last round](docs/media/ejection-port.gif)](docs/media/ejection-port.mp4)

**Works, but does not look right up close.** These are the last two rounds, one picture for each millisecond while the gun works. After the last one the empty magazine pushes the catch up and the slide stays open. The trigger finger is too straight, and the smoke at the muzzle looks like petals or cotton.

### 2. The same shot twice, then a hand's width aside

[![Left: hit in the shoulder. Right: hit 10 cm further in](docs/media/same-shot-and-10cm-aside.gif)](docs/media/same-shot-and-10cm-aside.mp4)

**Passes.** Fired twice with the same numbers, every bone is in the same place, bit for bit, for eight seconds. With the aim moved by 10 cm (right), he holds on to the bench and goes down five seconds later.

### 3. A shove, harder each time

[![Someone takes one step, then three, then falls](docs/media/shoves.gif)](docs/media/shoves.mp4)

**Partly passes.** Pushed from behind, he sways at 10 and 20 N·s, takes one step at 30, three at 80, and falls at 180. The film shows all five, and the picture above the last three. We saw no switch between them. Three things are wrong: he hardly bends at the hips, his feet slide about 8 cm with each step, and at the last shove he goes over stretched out like a diver.

### 4. Down the stairs, over the railing, onto another body

[![A body goes down the stairs](docs/media/down-the-stairs.gif)](docs/media/down-the-stairs.mp4) [![A body goes over the railing](docs/media/over-the-railing.gif)](docs/media/over-the-railing.mp4)

**Passes.** All three lie still within 2.1 seconds. `sim/tests/falls.rs` checks that nothing drifts by more than half a millimetre afterwards, and that nothing sinks more than 6 mm into anything at rest or 3 cm on the way.

[![Someone falls onto a body on the floor](docs/media/onto-a-body.gif)](docs/media/onto-a-body.mp4)

### 5. Through drywall

[![A shot through plasterboard into someone behind it](docs/media/through-the-wall.gif)](docs/media/through-the-wall.mp4)

**Passes.** The hole, the dust and the weaker hit come from the one bullet's path. Daylight shows through the hole from the dark side:

![The hole from the dark side and from the sunny side](docs/media/hole.jpg)

### 6. With the picture off

**Partly passes.** In blind trials that compared clips by measurement, the gun was named right 9 times out of 9 and the size of the room 10 out of 10, both before the last repairs to the sound. What the bullet hit was right 17 times out of 27 after them, because bench, tile and concrete are taken for each other. Nobody has judged it by ear yet.

### 7. Ten bodies and 500 cases at 60 pictures a second

**Does not pass.** An M1 MacBook Air held 44 pictures a second, against 53 with five people standing and 45 under fire. Those numbers are from the build before this one.

## What falls short

- **The shoulder hit**, the moment everything was built towards, does not convince yet. Three fresh reviewers saw it from almost this state, and none of them passed it. In 13 of 40 runs a foot hangs in the air for half a second or more. Some people tip over along the wall like a plank. The first second looks alike in everyone.
- **After a fall** nobody crawls, and some people roll on their back two or three times before they get up.
- **Bystanders**: the man on the platform crouches and never leaves. Feet lag behind when someone turns on the spot.
- **Speed**: emptying a magazine while walking ran at 23 pictures a second in the build before this one. Two causes are fixed since, but not measured yet.
- **Blood** is hard to see on dark shirts, and in full sun the wound on the red jumper gets a dark ring.
- **Sound**: our gunshot can still be told from a real recording.
- **The carbine and the shotgun** are simulated, but nobody can hold or load them yet.
- **The street** outside is on its own branch, `claude/project-thread-3xtr8w`, and opens with `?world=street`.

## Film it

Nobody has to be at the keyboard. The same take gives the same pictures and the same sound every time.

```sh
cd web
node tools/capture.mjs takes/port.mjs out n=15    # a whole magazine at the ejection port, 1 ms apart
node tools/capture.mjs takes/shove.mjs out        # one person shoved harder and harder
node tools/capture.mjs takes/wall.mjs out         # through a sheet of plasterboard into someone behind it
node tools/capture.mjs takes/panic.mjs out        # the whole room under fire
node tools/play.mjs out                           # the real app, played with mouse and keys
node tools/session.mjs sessions/point.mjs out     # the same on a clock of its own: a film as a fast machine would show it, and checks of aim, view and time
node tools/rewind.mjs                             # looks back over ten seconds in every way and compares, and plays with the time keys
node tools/crane.mjs                              # zooms, turns and walks from every side and checks the camera, in 3 s
node tools/aside.mjs                              # shoots people among the furniture and checks what gets out of the way of whom, in a minute
node tools/speed.mjs                              # what the simulation costs per picture
```

Films need `ffmpeg` and a Chromium that Playwright can find.

## Time it

Put `?measure` behind the address the preview prints, for example `http://localhost:4173/?measure`, and press Start. The game plays three scenes by itself (five people standing, a room under fire, ten bodies with 500 cases and broken glass) and then shows its timings with a button to copy them. It takes about two minutes. Plug the computer in, make the window large and keep it in front. Nothing is sent anywhere.

## Where things are

| | |
|---|---|
| `sim/` | the physics, in Rust: bodies, contacts, bullets, materials, people, air. Runs in the browser as WebAssembly and natively for tests and training |
| `sim/crates/gunmech` | the works of each gun |
| `sound/` | every sound, made from the simulation's events; no recordings |
| `web/` | the renderer, the app and the capture tools |
| `assets/` | scripts that make the room, the people and the guns; licences in `assets/LICENSES.md` |
| `spec/` | the room, the materials, the people and the guns as data |
| `docs/` | the brief, the contracts between the parts, how the simulation works |

`bash tools/setup.sh` prepares a machine for work on all of it, `bash tools/wasm.sh` rebuilds the simulation for the browser, and `cd sim && cargo test --profile quick` runs its tests.
