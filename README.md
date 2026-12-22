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
| R | reload, or clear a jam |
| G | drop the gun, or pick the nearest one up |
| F and drag | pull a person or a thing by the point under the pointer |
| V | shove what is under the pointer |
| Right drag, wheel | orbit and tilt, zoom |
| Space, full stop | hold time, then go on a step at a time |
| 1 to 7 | full speed down to a hundredth |
| Left, right | run the last ten seconds back and forth, from any side |
| O | show the forces |
| B | your own shooter gets a small hidden push when he loses his balance, at most 15% of his weight and drawn in white with O. This switches it off or on |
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
