# What people do when a bullet strikes, and when

The numbers behind `sim/src/person/reflex.rs`, `plight.rs`, `instinct.rs` and `harm.rs`. Gathered on 2026-12-22 from
papers and case reports, then checked claim by claim by someone who had written none of it. "Measured" has a source here.
"Set" is our own number, chosen to agree with what is measured and with how the body looks.

## The bullet does not push
A 9 mm bullet carries about 2.7 N·s, 0.03 m/s for an 80 kg body ([FBI, 1989](https://archive.org/details/fbi-handgun-wounding-factors-and-effectiveness)).
Only a hand, forearm or foot can be seen to jerk from it. Everything else a person does comes from nerves, damage and weight.

## The first second
| When | What | |
|---|---|---|
| 30 to 40 ms | The lids begin to shut, everyone, every time | measured ([review, 2022](https://pmc.ncbi.nlm.nih.gov/articles/PMC9619152)) |
| 58 ms (40 to 136) | Neck muscles fire, then the volley runs down: back 60, belly 65 to 70, shoulder and biceps 67 to 80, thigh 75, shin 66 to 85, forearm 73 to 82, hand 99 | measured, same review and [Sanders 2015](https://pmc.ncbi.nlm.nih.gov/articles/PMC4928472) |
| 54, 76, 85, 100, 125 ms | First visible: eyes, lips pulled sideways, neck, head, trunk | measured on film after a real pistol shot, 27 people ([Ekman, Friesen, Simons](https://www.aqualide.com/upload/texte/text98.pdf)) |
| to 0.30 s | The face is clear again. 11 of 27 lowered the brow, none raised it | measured, same film |
| to 0.5 s, to 1.0 s | Head, then trunk, back where they were | measured, same film |
| 0.24 to 0.46 s | The hand starts for the wound | set |
| 0.6 to 2 s | It arrives, flat, and presses with 20 to 60 N | set; nobody has measured it |

* The pattern is flexion: eyes shut, neck and trunk bend forward, shoulders up and slightly out, elbows bend. Both sides of each joint pull
  at once, which is why it looks abrupt. Nobody throws their arms out or their chest forward. Raters who judged acted reactions took exactly that for a sign of faking.
* 26 of 27 moved the neck and 24 the trunk after a pistol shot. Legs answer in about a quarter of cases, and more often in the leg that carries weight ([Nonnekes 2013](https://pubmed.ncbi.nlm.nih.gov/23500095/)).
* An expected shot gets half the reaction. The body's part is about 40% weaker by the second to fifth shot, the blink is not.
* Someone walking walks on. The next step is a little shorter ([Nieuwenhuijzen 2000](https://pubmed.ncbi.nlm.nih.gov/10899184/)).
* About a quarter to a third of badly hurt people feel no pain at first ([Melzack 1982](https://pubmed.ncbi.nlm.nih.gov/7145438/), no gunshots among them).

## Then
* A chest hit: grunt, trunk bent to the side of the wound, hand flat on the ribs, elbow clamped, short shallow breaths, 25 to 35 a minute.
  Most stay up for seconds to minutes unless the brain, the cord or a great vessel is hit.
* A belly hit: folds forward, one or both hands on it, walks bent, then kneels, then lies on the side with hips and knees drawn up.
* A broken pelvis or thigh bone: that leg gives at the next loading. Soft tissue only: often runs or limps on, and the limp grows.
* Foot and shin: the foot is snatched up once the weight is off it, hopping, then down to hold it.
* Shoulder and arm: the arm hangs or is held against the body, the other hand covers it, and the person usually stays up.
* A vest that stops the bullet: grunt, short fold, a caught breath, a hand to the spot. Most keep their feet.
* Nobody has published a filmed series of collapse times by wound. The odds and times in `plight.rs` are set.

## Going down
* All blood flow to the brain stopped: out after 4 to 10 s ([neck cuff studies](https://pmc.ncbi.nlm.nih.gov/articles/PMC3848716)). First the eyes fix and the person slows, stance wide, swaying.
* Out on their feet, about half fold limp and half topple stiff ([Lempert 1994](https://case.edu/med/neurology/T_et_al-1994-Annals_of_Neurology.pdf)). Lean and momentum choose the way.
* A limp fall has the pelvis down after 0.45 to 0.7 s and never sooner than free fall, 0.43 s. A stiff topple takes 0.9 to 1.6 s.
* Eyes stay open in three of four who are out. Half show a few small jerks in the first 15 s ([2018](https://pubmed.ncbi.nlm.nih.gov/29549227/)). We leave the jerks out, because a body that is out must never seem to move by itself.
* Gasps after the heart stops: about one in three, one to three a minute, for a few minutes.
* The old table of heart rate against blood loss fits 9% of patients ([36,504 cases](https://pubmed.ncbi.nlm.nih.gov/22835498/)). Paleness, thirst and apathy are the reliable signs. Sweat is not.

## Pain on a face
Brow down and together, lids tight, upper lip and nose raised, now and then the mouth pulled open, never a steady mask. It comes 0.3 to 1 s after the hit, in waves of 1 to 4 s
with 2 to 10 s between, all parts rising and falling together. About one person in five shows little. A wave often rides on a breath or a movement.

## Blood on cloth
* The hole: a dark ring of bullet wipe 9 mm across, 1.5 to 2.5 mm wide, round an open centre of about 5 mm with loose yarn ends. Exit: a slit or tear of 8 to 20 mm, no ring.
* Red shows after 0.5 to 3 s, 2 to 10 s later through denim or fleece (set). Before that there is only the hole.
* A drop on jersey soaks in for half a second, then spreads and has finished after about 2 min, 10 min on woven cotton ([NIJ 248671](https://www.ojp.gov/pdffiles1/nij/grants/248671.pdf)).
* Jersey holds about 0.035 mL per cm². So an oozing wound (0.02 mL/s) marks 8 mm after 1 s, 18 mm after 5 s and 4 to 5 cm after 30 s, and a steady flow (0.2 mL/s) marks 2.5 cm, 5.5 cm and 13 cm.
* Round at first, then a teardrop, taller than wide. What the cloth cannot hold runs down in tongues 5 to 10 mm wide and stops at folds, belt and hem.
* On white cotton wet blood is near sRGB (88, 12, 13) and dry blood (117, 34, 21). On red cloth it is dark maroon, on navy near black, on black only a gloss.
* Fed cloth shines near the hole. The rest is damp-matt within seconds and fully matt after half an hour or more.
* A fresh pool on a sealed floor is about 2 mm thick, near black in the middle and red at the thin edge.
