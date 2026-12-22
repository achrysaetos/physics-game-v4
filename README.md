# The shop

A half-renovated shop, a gun, and people who balance on their own muscles. One simulation moves everything: the parts inside the gun, the bullet, the case, the glass, the furniture and the bodies. No animation clip plays anywhere.

## Run it

Node 20 or newer, and a browser with WebGL2 (Chrome, Edge or Safari on a Mac).

```sh
cd web
npm install
npm run build
npm run preview    # then open the address it prints
```

`npm run dev` does the same without the build, for working on it. The first start loads about 100 MB from your own disk and takes a few seconds.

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
