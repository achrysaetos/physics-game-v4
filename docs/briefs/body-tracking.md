# Body B: a controller distilled from tracked motion

Caches: `mocap`. Paths: a new module beside the existing one (`sim/src/person/track*.rs`, `train/track/`, `sim/policies/`), so both controllers can live in one build and be compared.

Same goal and same test table as `docs/briefs/body-learned.md`; read it in full. It is thread "Body A"; you are the second attempt by a different method, and the better body wins. Take Body A's simulator speed-up when it lands.

Method to try:
1. Retarget CMU and 100STYLE clips to the 22 segments (`train/mocap.py` has a start): natural idle standing with weight shifts, small steps in every direction, walks at several speeds, turns, stops, crouching, stumbles and recoveries, sitting and lying down, getting shoved if the library has it.
2. Train physics-based tracking (reference state initialisation, early termination, adaptive clip sampling) under the real delays, torque limits and random shoves. Then distil into one policy that needs no clip at run time: either a low-dimensional latent skill space with a high-level policy trained on the tasks, or direct student distillation plus reinforcement learning. Motion data may never drive a body in the game; only the network and the physics run there.
3. Fine-tune on the shove, fall, injury, slump and crawl tasks from Body A's brief, keeping the motion natural by staying in the latent space.

Publish the same films and table under `/mnt/project-files/proof/body-b/`. If after about 10 hours of training yours is clearly behind Body A, say so and offer your clips, retargeting and prior to that thread instead.
