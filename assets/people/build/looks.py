"""What each person wears and how it is painted."""
import clothpaint as C

CAUC = "middleage_caucasian_male/middleage_lightskinned_male_diffuse.png"

NAVY, CREAM, RUST, SLATE = (.030, .042, .075), (.46, .42, .34), (.22, .060, .035), (.10, .13, .16)
CHECK = [(26, SLATE), (4, CREAM), (8, NAVY), (4, CREAM), (26, SLATE), (30, NAVY), (6, RUST), (30, NAVY)]

LOOKS = {
    "p01": dict(
        skin=dict(photo=CAUC, paint=dict(beard=.55, hair=(.055, .036, .022), dirt=.5, age=.45)),
        eyes=dict(colour=(.115, .075, .040), inner=(.20, .12, .05)),
        hair=dict(style="short", colour=(.060, .036, .020), grey=.06),
        legs=dict(drape=dict(fabric="denim"), material="cloth_jeans", paint=lambda c, i: C.denim(c, i, wear=.55, dirt=.55), detail=("denim", .27, .9)),
        top=dict(drape=dict(collar={}, split=.075), material="cloth_shirt", paint=lambda c, i: C.shirting(c, i, warp=CHECK, napped=True, wear=.45, dirt=.4), detail=("flannel", .29, .8)),
    ),
}
