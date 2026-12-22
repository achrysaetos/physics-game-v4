# The bench, the screws, the box, the wall and the floor in numbers

What `sim/src/rub.rs`, `sim/src/rods.rs`, the props in `assets/room/layout.py` and `sim/tests/spill.rs` are tuned to. Gathered on 2026-12-22 from
standards, papers, shop listings and recordings, then worked through again by someone who had written none of it. "Measured" has a
source, "derived" is worked out from measured things, "estimate" is a judgement.

## Screws
| What | Value | Range | |
|---|---|---|---|
| Mass of one 5.0x50 countersunk wood screw, zinc plated | 4.35 g | 4.2-4.8 | measured ([1](https://kramp.com/shop-bg/en/p/wood-screw-5x50mm-pz2-countersunk-kramp--SPS550P200), [2](https://rawlplug.com/global/en/p/uc-5050)) |
| Mass of a full 200 box (Rawlplug UC-5050) | 0.89 kg | 0.835-0.96 | measured ([1](https://rawlplug.com/global/en/p/uc-5050)) |
| Head diameter / head height / thread outer / thread core / smooth shank diameter | 9.7 / 5.0 / 5.0 / 3.0 / 3.5 mm | 9.5-10.0 / 4.8-5.2 (plain Wuerth head 3.2 +/-0.4) / 4.75-5.0 / 2.7-3.15 / 3.4-3.75 | measured ([1](https://www.dibt.de/pdf_storage/2021/ETA-21!0826(8.06.03-194!21), [2](https://www.dibt.de/pdf_storage/2018/ETA-11!0190(8.06.03-125!17)) |
| Thread pitch; thread flank angle; thread length on a part-thread 50 mm screw | 2.2 mm; 40 deg; 32 mm | 2.0-2.4; 37-43; 30-32 (full thread 44) | measured |
| Length of the conical point | 6 mm | 4-8 | estimate |
| Steel volume | 0.555 cm3 | 0.53-0.60 | derived |
| Centre of mass from the flat top of the head | 18.5 mm | 17.5-19.5 | derived |
| Moment of inertia, transverse / long axis | 9.5e-7 / 1.3e-8 kg m2 | 8.9e-7 to 1.1e-6 / 1.1e-8 to 1.6e-8 (ratio about 72-80) | derived |
| Outer size of a 200 box | 180 x 90 x 55 (inside about 178 x 88 x 53) mm | The box colleague assumed 150 x 105 x 75. The base area is the same within 1 %, so the fill height is the same | measured ([1](https://www.corkbp.ie/r-qcp-chipboard-screw-5-0-x-50-box-of-200-46333.html)) |
| Packing fraction of plain rods, aspect ratio 10, in a container of radius about one rod length | 0.36 | 0.32-0.40; unlimited container 0.47 | measured ([1](https://faculty.college.emory.edu/sites/weeks/lab/papers/freeman19.pdf)) |
| Steel fraction and bulk density of loosely poured 5x50 screws | 0.20; 1570 -; kg/m3 | 0.17-0.23; 1330-1800 | derived |
| Fill height of 200 screws in the box | 35 mm | 31-42; about 2/3 of a 53 mm box, about half of a 75 mm box | derived |
| Circle drawn by the head rim / by the thread end when rolling without slip | 88 / 44 mm radius | 80-97 / 39-51 | derived |
| Tilt of the axis at rest; centre-of-mass height at rest; own turns per full circle | 3.2 deg; 3.85 mm; 18 | 2.8-3.6; 3.7-4.0; 16-20 | derived |
| Speed below which a rolling screw is held by its own thread / by 0.2-0.5 mm concrete texture | 0.033 / 0.08 m/s | 0.03-0.035 / 0.06-0.10 | derived |
| Rolling resistance coefficient, rough dusty concrete / smooth floor or planed wood | 0.10 / 0.02 | 0.05-0.15 / 0.01-0.04 | estimate |
| Static friction, rolled steel plate on concrete, DRY | 0.57 | 0.57 dry, 0.65 wet recommended; averages 0.57-0.70 over both states, so do not use 0.70 as a dry value. AISC paper quotes 0.43-0.70 | measured ([1](https://ascelibrary.com/doi/10.1061/%28ASCE%290733-9445%281985%29111%3A3%28505%29)) |
| Friction of an embedded steel bar as the interface grinds to dust, start to end | 0.43 to 0.20 | decay length 3 mm; constant fits 0.45 peak, 0.28 end | derived |
| Sliding friction to use, screw on dusty concrete | 0.45 kinetic, 0.57 static | 0.30-0.60 kinetic; 0.45-0.65 static | estimate |
| Friction on planed wood, smooth steel measured / threaded screw to use | 0.20 / 0.30 | 0.165-0.263 means / 0.20-0.45 | estimate |
| Restitution of a steel ball on concrete at 4.25 m/s (upper limit for a screw) | 0.60 | 0.59-0.61 | measured ([1](https://hypertextbook.com/facts/2006/restitution.shtml)) |
| Ratio of successive hops of a single nail on a hard floor | 0.62 | 0.52-0.76, 4 drops | derived |
| Height of the first hop of a single nail | 0.13 m | 0.11-0.25 | derived |
| Contact-point restitution to use on concrete at 1-4 m/s | 0.45 | 0.30-0.50; 0 below 0.1 m/s. At 0.60 lone screws click for 1.25 s, too long against the recorded nails (0.45-0.75 s); at 0.30 only 0.28 s, too short | estimate |
| Impact speed and fall time from 0.9 m | 4.20 m/s; 0.43 s m/s; s | - | derived |
| Distance a lone screw ends from its first landing point, fall 0.9 m, sideways 0.3-0.7 m/s | 0.3 median; 0.8 at 90 %; 1.4 at 99 % m | my model 0.24/0.63/1.1, colleague 0.42/1.0/1.65; e 0.30: 0.1-0.2 median; sideways 0.7-1.7 m/s: 0.3-0.6 median, 0.85-1.4 at 90 % | derived |
| Scatter of the whole spilled box, measured from the box | half within 0.25; 90 % within 0.8; furthest 1.2-2.3 m | half 0.1-0.45 | estimate |
| Time from first contact until a lone screw lies still | 0.9 median; 1.4 at 90 %; last of 200 1.5-2.5 s | median 0.7 (mine) to 1.1 (colleague); with rolling loss 0.02: 0.93 median, 2.2 at 90 %, 3.4 at 99 %, up to 4-6 in the colleague's model | derived |
| Last audible impact (above 0.15 m/s) after the first, lone screw | 0.62 s | 10-90 % 0.48-0.82 (mine), 0.38-1.44 (colleague); recorded nails 0.45-0.75 | derived |
| Impacts per lone screw above 0.15 m/s / above 0.5 m/s, both ends counted | 10 / 6 count | 6-13 / 3-9 | derived |
| Share of screws that touch down more than once, real box | 0.7 | 0.5-0.85; lone screw 0.92-1.0 | estimate |
| Impact density in the first 0.3 s of the spill | 3000 impacts/s | 1000-5000 (lower limit widened: heap contacts and a slow pour cut it) | derived |
| Separable clicks in the recorded nail-box spill, 0.25-1.5 s after the hit, then 1.5-2.0 s | 60-95, then about 50 clicks/s | lower limits; 8-20 single ticks/s later, to about 3.5 s | derived |
| Level after the main hit in that recording, 250 ms averages | -10 at 0.25 s; -19 at 0.5; -30 at 1.0; -44 at 1.5; -59 at 2.0 dB | +/-1 | derived |
| Frequency content of the spill | median 7.4 whole event; 4.9 in the tail (0.3-2 s after) kHz | 10-90 %: 2.6-14.5 whole, 1.8-10 tail; 96 % of energy above 2 kHz | derived |
| First free bending tones of a 5x50 screw | 5.2; 16; 31 kHz | 5.0-6.5; 15.5-19; 30-38 | derived |

## The cardboard box
| What | Value | Range | |
|---|---|---|---|
| Board type to assume | E-flute corrugated, 1.6 mm mm | 1.5-1.75; folding carton 0.45-0.6 also plausible | estimate |
| Empty mass | 0.035 kg | 0.02-0.05 | derived |
| One 150 x 52.5 mm flap, mass and inertia about the crease | 2.8 g; 2.6e-6 kg m2 | 2.2-4.0 g | derived |
| Panel bending stiffness, E-flute 508 g/m2, stiff / soft direction | 1.87 / 0.60 N m per m width | B-flute 415 g/m2: 3.39 / 1.54; at 90 % humidity 50 % / 32 % remain | measured ([1](https://sparrow.up.poznan.pl/tomasz.garbowski/files/applsci-14-12012.pdf)) |
| Loss of bending stiffness across a crease | 63 (C-flute); more than 80 for E-flute as cited in the same paper % | 50-80+ | measured ([1](https://www.mdpi.com/2297-8747/29/4/70)) |
| Crease yield moment of a flap | 1.0 N m per m of crease (0.15 N m, about 3 N at the tip of a 150 mm flap) | 0.3 worked crease - 1.5 first fold | derived |
| Elastic crease stiffness, flap swing frequency, sag under own weight | 1.4; 45; 0.2 N m/rad per m; Hz; deg | 0.5-3; 27-66; 0.1-0.6. Scaling with thickness cubed instead of squared gives 2.4 | derived |
| Damping ratio for a flap crease | 0.06-0.1 | 0.04-0.15 | derived |
| Angle a creased board keeps after a 90 deg fold | 46-48 at release; 40 at 1 s; 33 at 60 s (extrapolated) deg | about half the fold for 30-60 deg folds | measured ([1](https://www.jstage.jst.go.jp/article/mej/advpub/0/advpub_16-00182/_pdf)) |
| Rest angle of the open flaps | 30 outward from vertical deg | 15 inward to 70 outward, each flap 10-25 deg different | estimate |
| Friction, cardboard on wood and cardboard on cardboard | 0.5 static, 0.375 sliding | 0.35-0.6 | estimate |
| Friction, cardboard on dusty concrete | 0.40 static, 0.32 sliding | 0.3-0.55 | estimate |
| Friction, cardboard on steel | 0.30 static, 0.22 sliding | 0.2-0.4 | estimate |
| Edge crush strength | 6.36 (E 508 g/m2); 4.51 (B 415 g/m2); 4.4 (light E) kN/m | 4.0-6.4; 85 % at 70 % humidity, 36 % at 90 % | measured ([1](https://sparrow.up.poznan.pl/tomasz.garbowski/files/applsci-14-12012.pdf)) |
| Strength of a new closed box under an even load (McKee) | 720-1110 N | simplified formula 1109/1030/718, full formula 1016/956 | derived |
| Collapse load to use, open and used, uneven load from a hip, knee or hand | 500, then a plateau of 300 N | 250-900; plateau 150-500 | estimate |
| Work to flatten it, compared with the falling man | 20 against 314 J | 10-35; 314 J = 80 kg x 0.4 m | derived |
| Flattened height, empty / still holding all screws / empty after release | 8 / 36 / 30 mm | 5-12 / 31-43 / 15-45 | derived |
| Thickness recovery and strength after 70 % flat crushing (B-flute) | 61-63 % of thickness; 52 % of edge strength; 35-45 % of bending stiffness % | at 40 % crush about 85 % of thickness | measured ([1](https://sparrow.up.poznan.pl/tomasz.garbowski/files/energies-14-03203-v2.pdf)) |
| Speed after a 0.9 m fall, full (0.93 kg) / empty with air drag | 4.20 (8.3 J) / 3.7 m/s | - / 3.6-3.7 | derived |
| Corner pushed in by a 0.9 m drop with screws | 8 mm | 3-17 corner; 0-3 flat face; tearing about 5-15 % of drops (estimate) | estimate |
| Restitution on concrete, empty / with loose screws | 0.35 / 0.10 | 0.15-0.5 / 0.03-0.2. If screws are simulated one by one, give the shell the empty value | estimate |
| Lowest panel notes of the empty box, and decay | 290, 440, 580 Hz; about 30 ms Hz; ms | 200-650 Hz (lower for walls with a free top edge); 20-80 ms (estimate). Corrects the garbled decay row | derived |

## Wall, floor and dust
| What | Value | Range | |
|---|---|---|---|
| Leather sole on dry ground concrete or worn screed | 0.37 | falls 0.46 to 0.35 as load rises 16 to 50 N (on marble); wet screed 0.19 | measured ([1](https://nvlpubs.nist.gov/nistpubs/jres/40/jresv40n5p339_A1b.pdf)) |
| Rubber sole on the same dry floors | 0.65 | 0.64-0.65; wet 0.60 ground concrete, 0.28 worn screed | measured ([1](https://nvlpubs.nist.gov/nistpubs/jres/40/jresv40n5p339_A1b.pdf)) |
| Effect of fine dust on a rubber slider, smooth / rough surface | smooth 0.93 to 0.21 and 1.28 to 0.25; rough (Rz 34 um) changes by less than 0.02 | powder below 50-60 um forms a film the slider rides on | measured ([1](https://eprints.whiterose.ac.uk/id/eprint/9162/1/1_trib_int_slipping_paper_-_pre_submit.pdf)) |
| Sole friction to use on the dusty floor | trowelled smooth 0.25; rough screed: leather 0.35, rubber 0.55 - (kinetic) | 0.20-0.35; 0.30-0.42; 0.45-0.65 | derived |
| Clothed body sliding on dry road surface (nearest measured case to a man on concrete) | 0.55 | 0.45-0.72 dry asphalt sliding; 0.51-0.61 and 0.61-0.71 dry road; nylon 0.54-0.65; wet 0.31-0.56 | measured ([1](https://yadda.icm.edu.pl/baztech/element/bwmeta1.element.baztech-b275f568-8db4-4629-86b9-ebf32a673c6f/c/AM74_08_wicher_EN.pdf)) |
| Denim seat on dusty concrete, kinetic, to use | 0.50 rough screed; 0.40 trowelled with dust film | 0.40-0.65; 0.25-0.50 | estimate |
| Slide distance of the seat on the floor from 1 / 2 / 3 m/s at friction 0.5 | 0.10 / 0.41 / 0.92 m | at 0.35: 0.15 / 0.58 / 1.31; at 0.65: 0.08 / 0.31 / 0.71 | derived |
| Hand on gypsum drywall, measured | fingers 0.46; palm 0.42 | fingers SD 0.15; palm SD 0.10-0.12; 10 drywall workers, bare and gloved hands pooled | measured ([1](https://stacks.cdc.gov/view/cdc/196408)) |
| Skin on bare plaster, to use | 0.45 | 0.3-0.8; the high end only for a clean damp palm at first touch | estimate |
| Cotton shirt on bare plaster / on matt-painted plaster | static 0.50, kinetic 0.40 / static 0.42, kinetic 0.35 | kinetic 0.30-0.55 / 0.28-0.50 | estimate |
| Denim on bare plaster, kinetic | 0.45 | 0.35-0.55 | estimate |
| How little the wall slows the downward slide of an 80 kg man leaning with 200 N | 8.3-8.8 instead of 9.81 m/s2 | 80-120 N of wall friction = 10-15 % of body weight | derived |
| Trunk angle above the floor below which a half-sitting body slips flat, seat friction 0.35 / 0.5 / 0.65 | 59 / 48 / 39 deg | wall friction 0.35-0.5 changes it by about 1 deg; braced legs with rubber heels lower it | derived |
| Plaster build-up and set density on brick | 11 mm undercoat + 2 mm finish; 845 mm; kg/m3 | up to 25 mm total; 800-845 | derived |
| Compressive strength class of the undercoat (B4/20/2) | at least 2.0 N/mm2 | real product 2-6 (estimate) | measured ([1](https://cdn.shopify.com/s/files/1/0222/7290/1216/files/PDS-Thistle-HardWall.pdf)) |
| Peak force of a back or shoulder on the wall at 1 / 2 / 3 m/s | 1.0 / 2.0 / 3.0 kN | 0.95-1.2 / 1.9-2.5 / 2.8-3.7. Volunteer shoulder tackles passed 1.1 and 1.7 kN at a low and a medium speed (speeds not seen) | derived |
| Peak pressure of the clothed back at 1 / 2 / 3 m/s | 0.03 / 0.07 / 0.12 MPa | 0.01-0.09 / 0.03-0.36 / 0.05-0.8. The earlier range 0.03-0.30 did not cover its own assumptions | derived |
| Does a broad body hit damage 13 mm plaster bonded to brick? | no dent and no crack at 1-3 m/s if well bonded | margin to 2 MPa about 15-70 times at central values, 2.5 times in the worst corner; hollow patches and chases may crack or shed at 2-3 m/s (estimate) | derived |
| Local pressure of an elbow, heel or buckle at 1 / 2 m/s | 2.5 / 10 MPa | 1.3-4.2 / 5.3-17 (range corrected; earlier 1.7-3.3 and 7-13). Dents begin at about 1-2 m/s for hard edges | derived |
| Dent left by a hard rounded object of 30 mm diameter absorbing 1-5 J | 14-21 across, 1.6-3.6 deep mm | upper bound; a 0.5 kg, 50 mm ball from 0.5 m gives 20 across, 2 deep | derived |
| Powder rubbed off by one pass of cloth, bare / dusty or sanded / painted | 2 / 10 / 0.1 g/m2 | 0.5-5 / 5-20 / 0-0.3; ceiling 31-63 from tape pulls on weak cement mortar | estimate |
| White powder needed on dark cloth to cover 10 % / 50 % | 3.4 / 22 g/m2 | 20 um grains; half for 10 um | derived |
| Floor hidden by 10 / 30 / 100 g/m2 of 50 um dust | 12 / 31 / 71 % cover | 20 um grains: 27 / 61 / 96 | derived |
| Dust loading on a construction floor | 50 general; 150 near sanding or chasing g/m2 | 10-300; swept 2-10 | estimate |
| Still-air fall speed of gypsum grains 5/10/20/50/100/200 um | 0.0017/0.007/0.028/0.16/0.52/1.34 m/s | time to fall 0.3 m: 172/43/11/1.9/0.6/0.2 s | derived |
| Distance a grain thrown at 2 m/s travels before air stops it, 20/50/100/200/500 um | 5/27/94/320/1500 mm | earlier 6/32/105/270/720 used one fixed relaxation time, which is wrong for large grains. Grains above about 200 um land by gravity first | derived |
| Air speed squeezed out under a body in the last 20 mm of a flat fall at 1 m/s | up to 6.7 m/s | 1-5 realistic | derived |
| Share of floor dust lifted, footstep / dragged body / falling body | 0.1 / 1 / 3 % | 0.001-1 / 0.3-3 / 1-5 | estimate |
| Dust puff of a seated landing: mass, haze depth, height, reach, visible time | 0.5 g; optical depth 0.1; 0.25 m; 0.5 m; 2-4 s | 0.2-0.9 g; 0.04-0.2; 0.1-0.5 m; 0.3-0.8 m; 1-6 s, 10-20 s in a backlit beam | estimate |
| Airborne silica peak while dry-brushing concrete dust | 1-2 mg/m3 | 8 h limit 0.1 | measured ([1](https://www.hse.gov.uk/construction/healthrisks/hazardous-substances/sweeping-cleaning.htm)) |
| Drag track widths, seat / boot heel / palm / finger, and dust ridge at the seat track edge | 350 / 65 / 85 / 15; ridge 1 high, 5 wide mm | 300-420 / 50-80 / 70-100 / 10-20; ridge 0.3-2 high, only at about 100 g/m2 or more | estimate |

## The workbench
| What | Value | Range | |
|---|---|---|---|
| Static friction, Douglas fir on concrete floors, measured | 0.58 smooth; 0.81-0.86 rough swept | 0.81 along, 0.86 across sweep marks; design values 0.5 and 0.6. Loose soil or grain on the floor lowered it significantly | measured ([1](https://bvbvf1.bib-bvb.de/vufind/PrimoRecord/cdi_fao_agris_US9127419)) |
| Code values for sawn wood on concrete, static | 0.55 smooth; 0.70 rough | 0.40 in EN 1995-2 (conservative); not above 0.3 if not swept clean (safety cap, not physics) | estimate |
| Moving friction, end-grain wood columns on smooth stone | 0.5 | steady over many cycles; static 0.4-0.5 | measured ([1](https://www.iitk.ac.in/nicee/wcee/article/14_12-01-0050.PDF)) |
| Foot friction to use on dusty concrete, static / moving | 0.55 / 0.45 | 0.40-0.70 / 0.35-0.55; the high ends for rough clean floor | estimate |
| Loaded mass, height of centre of mass, pitch inertia across depth / along length | 64.5 kg; 0.63 m; 8.3 / 26 kg; m; kg m2 | 0.60-0.68 m; my estimate of the inertias 8.2 and 25 | derived |
| Horizontal push that starts sliding | 350 N | 253 (mu 0.40) - 443 (mu 0.70); empty 52 kg bench 204-357 | derived |
| Push at the top long edge that lifts the near feet; friction above which it rocks instead of sliding | 252 N; 0.40 N; - | 203 N empty; at real friction it rocks before it slides. Short-end push: 647 N, friction 1.0, so it slides | derived |
| Energy and angle to tip it right over across the depth | 57 J; 29 deg J; deg | end over end 296 J; near feet must rise 0.34 m | derived |
| Peak force, side of the hip on a fixed plate at about 1 m/s | 1004 N | SD 115, deflection 26 mm; other study 1155 low BMI, 1415 high BMI | measured ([1](https://uwspace.uwaterloo.ca/items/3d3a7b76-ad8a-402c-a759-92af30f0904d)) |
| Contact stiffness to use for the hip, broad contact | 30 kN/m | 15-50; 1004 N/26.3 mm = 38; local soft tissue softer at first (thigh 4.4 then 12.3, pelvic bone point 18.5 then 78 N/mm) | derived |
| Effective body mass in a glancing hip hit, 80 kg man | 25 kg | 15-40; the same data give 18 (energy) and 27 (F x/v^2) | derived |
| Peak hip force on the free-standing bench at 1 / 1.5 / 2 m/s | 700 / 1000 / 1350 N | 615-790 / 910-1150 / 1200-1500 for 25-40 kg | derived |
| Hip contact time | 80-105 ms | 50-120; peak force 25-33 ms after touch | derived |
| Rise of the near feet after a square hit on the long edge at 1 / 1.5 / 2 m/s | 16-37 / 42-92 / 81-197 mm | tilt 1.4-3 / 3.5-7.6 / 7-16 deg; it does not go over. With 200-400 N of the man's weight on the edge: 1-8 mm at 1 m/s | derived |
| Net floor travel after that hit | 0-10 at friction 0.65/0.5 mm | creep back toward the man 10-45 at friction 0.5/0.4, up to 55-75 for 40 kg at 2 m/s (upper limit raised) | derived |
| Travel when hit on the short end at 1 / 1.5 / 2 m/s | 12-40 / 34-96 / 64-175 mm | 25-40 kg, friction 0.65/0.5 to 0.5/0.4; no foot lift | derived |
| Turn when the long edge is hit 0.7 m from its middle | 1-4 deg | moves the end 10-65 mm | derived |
| Sway frequency, damping and racking stiffness at the top | 7 Hz; 5 %; 80 N/mm | 4-11 Hz; 3.5-10 %; 27-200 N/mm; 1 kN racks the top 5-17 mm in the likely 60-200 range | estimate |
| Bending note of the 45 mm top | 36-65 Hz | simply supported 1.6 m to free 1.8 m | derived |
| Friction of tins on the wooden top | 0.35 | 0.2-0.6 | estimate |
| Slide of loose items per speed step of 0.3 / 0.5 / 0.8 / 1.0 m/s | 15 / 42 / 109 / 170 mm | for friction 0.3; at 0.35 multiply by 0.86 | derived |
| Sideways acceleration that topples 1 L tin / 5 L tin / mug / jar / spray can | 0.83 / 0.90 / 0.84 / 0.54 / 0.33 g | squat items slide first; spray cans fall over | derived |
| Speed at which a sliding item topples when its base is stopped, spray can / jar / mug / 1 L / 5 L tin | 0.38 / 0.54 / 0.80 / 0.92 / 1.26 m/s | solid-cylinder assumption | derived |
| Landing speed of the lifted edge and hop of items on it | 0.5-0.8 m/s; 1-5 mm | 37-92 mm lift; elastic ceiling 13-30 mm | derived |
| One-hand breakaway force, square rail overhead / round bar | 337 / 435-691 N | rail +/-24; round rung 0.63-0.74 of body weight | measured ([1](https://pmc.ncbi.nlm.nih.gov/articles/PMC8829586)) |
| Hand force people really use when suddenly thrown off balance | 73 N | 30 small jerk; 120-140 when recovering balance on a rail while walking | measured ([1](https://summit.sfu.ca/_flysystem/fedora/sfu_migrate/12039/etd6947_TSarraf.pdf), [2](https://pmc.ncbi.nlm.nih.gov/articles/PMC9969491)) |
| Limit and duration of a one-hand catch on the 45 mm edge while falling | 250 N for 0.3 s N; s | 100-350 N; 0.1-0.6 s. Takes about 0.9 m/s off 80 kg, so it turns him and does not stop him | estimate |
| Can the hand pull the bench over? | it lifts the far feet at 252 N but rarely tips it | needs 57 J, i.e. 250-350 N over 0.2 m or more | derived |
| Delay before any muscle reaction to the stumble | 90-140 ms | arm movement starts within 200 ms | measured ([1](https://summit.sfu.ca/_flysystem/fedora/sfu_migrate/12039/etd6947_TSarraf.pdf)) |

## How it looks and sounds
- screws: order of a small nail-box spill: about 0.4 s of soft rattle in the box, one broadband crash of 20-50 ms, 4-6 strong secondary hits within 0.5 s, a thinning hiss-like rattle to about 2 s, then single ticks to about 3.5 s. Level falls about 30 dB per second. Source: https://freesound.org/s/778254/ (level and spectrum re-measured)
- screws: the treble fades first: median frequency is 7.4 kHz over the whole event but 4.9 kHz in the tail. Source: my measurement of https://freesound.org/s/778254/
- screws: a lone nail gives 3-5 landings with shrinking gaps (346 then 263 ms; 456 then 288 ms). In 3 of 4 drops the first landing is a double click 13 ms apart, one end and then the other. Source: re-measured on https://freesound.org/s/814474/
- screws: the loudest click is often not the first contact but the second end slapping down or the second landing. Source: https://freesound.org/s/814474/
- screws: a handful of small screws gives about 25 clicks in 0.45 s with no single peak. Source: https://freesound.org/s/250259/
- screws: long thin pieces poured in a box jam into bridges and tangles with large empty pockets, so the surface stays uneven. Source: https://faculty.college.emory.edu/sites/weeks/lab/papers/freeman19.pdf
- screws: about a third of a part-thread 50 mm screw is smooth: 5 mm head cone, 13 mm shank, 32 mm sharp thread at 2.2 mm pitch down to the point. Source: ETA-21/0826 drawing, dibt.de
- screws (derived, not seen): a rolling screw curves on a circle of about 9 cm radius with the head outside and stops after part of a turn; at rest it lies about 3 deg tilted on head rim and one crest.
- screws (solver check, derived): the inertia ratio is about 75:1. In my test, integrating world-frame angular momentum with an ordinary orientation step at 12 kHz made spin grow from tens to over 5000 rad/s and screws rolled 20 m. Rotating the axis exactly about the angular momentum and keeping spin separate cured it. If screws in the sandbox roll on for metres, look for this first.
- box: a loaded crease bulges into a small rounded bead between two sharp lines from about 30 deg of fold, not a clean line. Source: https://www.jstage.jst.go.jp/article/jamdsm/5/4/5_4_385/_pdf
- box: a released fold jumps back to about half its angle at once, then opens slower and slower. Flaps hold their angle and do not hang. Source: https://www.jstage.jst.go.jp/article/mej/advpub/0/advpub_16-00182/_pdf ; second sentence derived
- box: small stiff panels crush in a line along the loaded edge rather than bulging wide. Source: https://wfs.swst.org/index.php/wfs/article/download/437/437 (applied to this size by inference)
- box: crushed board looks nearly normal again after minutes but is limp. Source: https://sparrow.up.poznan.pl/tomasz.garbowski/files/energies-14-03203-v2.pdf
- box (estimate): under a sideways hip it racks into a parallelogram, then folds flat; if it still holds the screws it stops at a lump about 35 mm high instead of going flat.
- wall: a body dragged by the shoulders leaves two roughly parallel heel lines; dragged by the feet it leaves one wide swath. Source: https://ojp.gov/pdffiles1/Digitization/44093NCJRS.pdf
- wall: on a smooth floor a slider leaves a clean stripe with loose powder pushed ahead; on a rough floor powder passes underneath and the track is only thinned and streaky. Source: https://eprints.whiterose.ac.uk/id/eprint/9162/1/1_trib_int_slipping_paper_-_pre_submit.pdf (the streaky look is inference)
- wall: fine dust re-settles later, so a faint film returns over fresh marks. Source: https://www.hse.gov.uk/construction/healthrisks/hazardous-substances/sweeping-cleaning.htm
- wall: dust tracks are hard to see in flat light and stand out in light skimming the floor from a window or lamp. Source: search excerpt of forensic footwear pages, exact page not opened
- wall (estimate): after sliding down bare plaster a dark shirt is white only on high points (shoulder blades, seams, folds), streaked vertically, with dark creases; the wall shows a faint burnished vertical band.
- wall (estimate): grit over 100 um hops 0.1-0.3 m and drops in under half a second; pale haze of finer grains rolls outward low on the floor and curls up at its front. It is pale and never opaque.
- bench: wooden feet sliding on stone rub steadily without digging in and barely mark it: expect wiped dust, not gouges. A protruding steel screw or foot scores mortar and its friction climbs from 0.5 to 0.8. Source: https://www.iitk.ac.in/nicee/wcee/article/14_12-01-0050.PDF
- bench: a loose-jointed timber frame wobbles slower and dies out faster than a tight one (6.2 to 5.2 Hz, 4.4 to 11.9 % damping). Source: https://www.mdpi.com/2075-5309/16/9/1742
- bench (derived by two simulations): a square hip hit on the long edge looks like a rock, not a shove: near feet lift 2-9 cm, far feet stay, the bench claps back almost where it stood. Only a hit on the short end visibly slides it.
- bench (derived): squat tins and mugs shift 1-10 cm and stay upright while spray cans and tall bottles fall; items stay still at first while the top moves under them.

## What nobody could find a number for
- Spill scatter is the least certain visible number. Two single-screw models differ by about 1.7 in distance and 1.6 in rest time; neither has screw-to-screw contact, box walls or the man. No footage or measured spill was found by anyone.
- No measured restitution, rolling resistance or friction for a loose screw, bolt or nail on concrete. The nearest are a steel ball (0.60, school experiment) and a steel plate (0.57 dry static, abstract only).
- Real packing density of loose screws: no table value found. Weighing 200 screws into a box and reading the height settles it.
- Box dimensions and screw weights from most shops are search excerpts of pages that refused to open. The board type and empty mass are not specified by any maker found.
- No crease moment for corrugated E-flute, and no friction value for cardboard on concrete or steel, after a dedicated search each. All crease numbers are scaled from 0.3 mm paperboard.
- No test of a person sitting, kneeling or landing on a small box: collapse load, plateau, flattened and rebound heights stay estimates.
- No friction test for cotton or denim on gypsum plaster. The best neighbours are a hand on paper-faced drywall (0.41-0.47) and a clothed body on dry road (0.45-0.72). Pulling a 2-5 kg weight wrapped in cloth across plaster would settle it.
- An unopened patent excerpt gave about 0.9 for uncoated gypsum-board paper on a sled. It conflicts with the hand-on-drywall values, the counter-surface is unknown, and it is not used.
- Friction of clothing or denim on the bench edge and the friction of the man against the box were covered by no topic.
