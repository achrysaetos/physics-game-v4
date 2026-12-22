# Falling and getting up: what real people do and what ours do

Measured on 2026-12-22 with `sim/examples/proof.rs` and `sim/examples/fallen.rs`, weights `web/public/assets/brain.bin` of the commit that brought this page.
A source marked "abstract" was read only as an abstract or as cited by another paper.

| | Real people | Ours |
|---|---|---|
| From lying to standing | 2.6 s at a mean age of 23, 3.7 s at 19 to 39 years, 5.7 s at 59 to 79 ([review with all studies](https://pmc.ncbi.nlm.nih.gov/articles/PMC7460168/), table 1) | From the first effort: a quarter within 2.6 s, half within 3.2 s, four in five within 4.8 s |
| Way of getting up | Very mixed. A quarter of young adults sit up straight and squat, others go over one side or over hands and knees (same review) | Over one hip and hand into a squat, or over hands and knees. Which one follows from how they landed |
| From losing balance to the floor | 0.7 to 1.2 s ([Hsiao and Robinovitch 1998](https://acnpsearch.tweb-dev.unibo.it/singlejournalindex/54943685), abstract) | 0.4 to 1.2 s from the start of the shove. The shortest are after 180 N·s and more, which already throws the body down |
| Head hitting the floor, speed downwards | Young adults who let themselves fall back on a mat: 3.2 m/s if told to let the head hit, about half if told to spare it (Choi 2017, abstract). Old people in real falls: 1.7 m/s (Elabd, thesis, abstract) | Ordinary falls: 1.3 m/s on average, 4 of 40 over 3. Thrown over with 260 N·s on the chest: 3.4 m/s |

Nobody has published the largest shove people recover from in N·s, so the shoves have nothing to be held against. The largest of 20, 40, 60, 90, 130 and
180 N·s, given to the chest within 0.2 s, after which each one still stands:

| | from the front | from behind | from the left |
|---|---|---|---|
| p01 | 90 | 130 | 90 |
| p02 | 60 | 90 | 60 |
| p03 | 130 | 180 | 130 |
| p04 | 90 | 130 | 90 |
| p05 | 60 | 130 | 90 |

Of 205 random falls (shoves of 120 to 230 N·s and feet pulled away, all six people, half of them with the pistol) 204 ended on the feet within 14 s.

## What still differs

* Head and shoulders land too hard after the most violent throws. People tuck the chin and roll. Bending neck and trunk away from the floor by a rule made it no softer.
* After a shove the feet slide about 8 cm for each step taken.
* Some roll on their back two or three times before they get going, where a healthy person would need one try.
* Nobody crawls. Somebody whose legs no longer carry him lies where he fell and does not drag himself away.

## Where crawling stands

`Wish::on_floor` already has an ask for it (crouch 1 with a speed) and `dream --crawl SHARE` gives that share of the practice to it. After 900
rounds at 0.35 the floor network still answers with getting up, and with weak legs with lying still, so `Life::beat` sets the wished speed on
the floor to nothing. Whoever goes on: practise on weakened legs as well (`hurt`), check with `proof BRAIN OUT floor` (the three rows
"crawls"), then drop that line in `beat`, and count falls again with `fallen`, because getting up must not suffer.
