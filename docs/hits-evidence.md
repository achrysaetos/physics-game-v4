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

## A shoulder, and not expecting it
Searched and checked a second time for the moment in the brief. Nobody has timed a standing, unready person after one pistol hit to the shoulder. What there is:

* **Up or down.** Of 31 severe nerve wounds to arm, armpit and shoulder, 22 did not fall at once, 6 fell awake, 3 fell senseless ([Mitchell 1864](https://api.wellcomecollection.org/text/v1/b21905939)). One pistol hit to an arm or leg stopped 14 % at once, one to the trunk 41 % ([Ellifritz](https://www.buckeyefirearms.org/alternate-look-handgun-stopping-power)). So most of ours keep their feet at first, and some do not.
* **A moment of weakness.** In nearly all of those 1864 cases it came with the hit, "more or less general and nearly instantaneous". That is the sag of the knee in `stagger.rs`. Which joints and how long is set.
* **The arm.** In 32 of 43 the whole limb lost its power at once, for minutes or for good. With no nerve hit it may be numb for a second or not at all: a teacher hit in the upper arm by a 9 mm went on moving furniture ([testimony](https://www.cbsnews.com/detroit/news/he-was-aiming-to-kill-me-oxford-teacher-molly-darnell-gives-emotional-testimony-during-trial-of-james-crumbley)). That is `numb` in `instinct.rs`.
* **They do not know.** A blow, a burn or a punch, and often nothing more until they look or see blood. The hand comes to the wound only then, 0.5 to 2.2 s here (set). Pain is late as often as not.
* **The struck side leads.** In the one film studied frame by frame, of a seated man hit by a rifle bullet through the right of the back, the struck shoulder goes in and down first, shoulders and trunk stiffen, and the cry comes about a third of a second later ([HSCA vol. VI](https://www.aarclibrary.org/publib/jfk/hsca/reportvols/vol6/pdf/HSCA_Vol6_2_Shots.pdf), [Itek](https://www.jfk-assassination.net/jbchit.htm); the order is sure, the times are disputed). Someone only frightened folds evenly and turns outward to the noise.
* **The step.** Someone thrown off balance starts the catching step after 0.25 to 0.29 s ([1999](https://augusta.elsevierpure.com/en/publications/factors-influencing-the-quick-onset-of-stepping-following-postura/)), steps in nine cases of ten, and is down about 0.7 s after the start if that fails ([2018](https://www.frontiersin.org/articles/10.3389/fneur.2018.00986/full)).
* **Down for good.** With the heart destroyed there are still 10 to 15 s of strength ([FBI, 1989](https://archive.org/details/fbi-handgun-wounding-factors-and-effectiveness)). Whoever goes down sooner from a shoulder lost the balance or gave up. The legs go first and the trunk outlasts them by a second or two (set).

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
