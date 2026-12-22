# Tools of the independent review

They read what the simulation shows from outside and change nothing.

- `queue.sh OUT LIST` films every line of LIST (`name take key=value ...`) with `web/tools/capture.mjs`, two at a time. Most takes step 1/30 s: give them `fps=30`, or the film runs at double speed.
- `node track.mjs TAKE OUT.json [key=value]` plays a take without pictures in a few seconds and keeps the bones 240 times a second and all events. The same take must print the same hash twice.
- `python3 hit.py X.json` says what each shot met, how far it passed from the left shoulder, and every wound. Look at this first: a take can miss.
- `python3 aim.py X.json,x,y,z` gives the angle between where the shooter was told to aim and where the bullet went.
- `python3 slip.py X.json` gives how far loaded feet slide. `python3 look.py X.json` gives the height of hips and head.
- `python3 rest.py X.json` gives wounds, when somebody is down, when the last movement ends and how much he creeps after it.
- `python3 down.py X.json` says who ends on the floor and when. With the take `web/takes/review/scare.mjs aim=x,y,z` (one shot into a wall, everybody in his usual place) nobody should.
- `GUNS=1 HZ=1000 node track.mjs ../../web/takes/port.mjs X.json n=15`, then `python3 cycle.py X.json`: how far and how fast the slide goes for every round, how the muzzle climbs, and what held the slide open.
- `sheet.sh FILM OUT.jpg FROM TO N COLUMNS [w:h:x:y]` puts N pictures of a film on one sheet, each with its time.

Takes made for the review are in `web/takes/review/`: the whole moment in one picture, bodies dropped down the stairs, over the railing and onto another, a body dragged by the wrist, and shots for the ear.

`hand.mjs OUT [WxH]` plays the real app from commands on its input (move, down, up, key, wheel, wait, shot, rec, cut): every picture moves the world by 1/30 s at most, so a slow machine still gives films of play at real speed. Feed it from a fifo to look at a picture before the next move. It needs about 8 GB while opening: run it alone.
