"""What each person wears and how it is painted."""
import clothpaint as C

CAUC = "middleage_caucasian_male/middleage_lightskinned_male_diffuse.png"
CAUC_YOUNG = "young_caucasian_male2/young_lightskinned_male_diffuse2.png"
CAUC_OLD = "old_caucasian_male/old_lightskinned_male_diffuse.png"
ASIAN = "middleage_asian_male/middleage_lightskinned_male_diffuse2.png"
AFRICAN = "young_african_male/young_darkskinned_male_diffuse.png"
AFRICAN_WOMAN = "middleage_african_female/middleage_darkskinned_female_diffuse.png"

NAVY, CREAM, RUST, SLATE = (.016, .022, .040), (.33, .29, .22), (.20, .036, .020), (.058, .076, .095)
CHECK = [(26, SLATE), (4, CREAM), (8, NAVY), (4, CREAM), (26, SLATE), (30, NAVY), (6, RUST), (30, NAVY)]

LOOKS = {
    "p01": dict(
        skin=dict(photo=CAUC, paint=dict(tone=(.425, .265, .185), beard=.80, hair=(.050, .032, .020), dirt=.5, age=.5)),
        eyes=dict(colour=(.115, .075, .040), inner=(.20, .12, .05)),
        hair=dict(style="short", colour=(.060, .036, .020), grey=.06),
        under=dict(colour=(.27, .265, .255)),
        legs=dict(drape=dict(fabric="denim", length_extra=-.016, hem=.445, knee=.435, thigh_ease=.030, hip_ease=.035), material="cloth_jeans", extras=dict(sheen=.15), paint=lambda c, i: C.denim(c, i, wear=.55, dirt=.55), detail=("denim", .27, .9)),
        top=dict(drape=dict(collar={}, split=.075, ease=.092, sleeve=dict(bicep=.405, elbow=.350, wrist=.285, cuff=.212, cuff_h=.062, extra=.014)), material="cloth_shirt", extras=dict(sheen=.28), paint=lambda c, i: C.shirting(c, i, warp=CHECK, napped=True, wear=.45, dirt=.4), detail=("flannel", .29, .8)),
    ),
    # olive canvas overshirt worn loose, black T-shirt and jeans
    "shooter": dict(
        skin=dict(photo=CAUC_YOUNG, paint=dict(tone=(.335, .200, .128), beard=.95, hair=(.016, .012, .010), dirt=.35, age=.25, seed=21)),
        eyes=dict(colour=(.070, .040, .020), inner=(.10, .055, .022), seed=8),
        hair=dict(style="crop", colour=(.017, .013, .011), grey=0, seed=23, beard=dict(length=.0050, count=2600, width=.0036)),
        under=dict(colour=(.022, .022, .024)),
        belt=False,
        leather=dict(dirt=.25, leather=(.030, .026, .023), lace=(.020, .019, .018), belt=(.018, .016, .015), thread=(.05, .045, .04)),
        legs=dict(drape=dict(fabric="denim", length_extra=-.014, hem=.40, knee=.41, thigh_ease=.026, hip_ease=.032, seed=9), material="cloth_jeans", extras=dict(sheen=.12), detail=("denim", .27, .7),
                  paint=lambda c, i: C.denim(c, i, dark=(.0085, .0088, .0098), light=(.050, .052, .057), thread=(.022, .022, .024), wear=.40, dirt=.35, seed=12)),
        top=dict(drape=dict(fabric="twill", collar=dict(leaf=.048, point=.074), split=.085, ease=.135, tucked=False, length=.735, seed=11,
                            sleeve=dict(bicep=.43, elbow=.375, wrist=.300, cuff=.225, cuff_h=.066, extra=.014)),
                 sew=dict(pockets=("l", "r")), material="cloth_shirt", extras=dict(sheen=.15), detail=("canvas", .25, .8), button=(.035, .03, .022),
                 paint=lambda c, i: C.shirting(c, i, dye=(.066, .064, .036), thread=(.13, .125, .075), asset="rough_linen", tile_m=.25, wear=.55, dirt=.40, seed=14)),
    ),
    # charcoal sweatshirt over mid-blue jeans, hair pulled back into a knot
    "p02": dict(
        skin=dict(photo=AFRICAN_WOMAN, paint=dict(tone=(.180, .098, .062), beard=0, hair=(.010, .008, .007), dirt=.15, age=.15, seed=31, freckle=.3)),
        eyes=dict(colour=(.045, .024, .012), inner=(.060, .032, .014), seed=5),
        hair=dict(style="back", colour=(.012, .010, .009), grey=0, seed=31, tune=dict(bun=.034), brows=dict(count=230, thick=.75, length=.0070)),
        belt=False,
        leather=dict(dirt=.35, leather=(.050, .032, .022), lace=(.045, .035, .026), belt=(.035, .022, .015)),
        legs=dict(drape=dict(fabric="denim", length_extra=-.012, hem=.385, knee=.385, thigh_ease=.018, hip_ease=.020, seed=5), material="cloth_jeans", extras=dict(sheen=.15), detail=("denim", .27, .9),
                  paint=lambda c, i: C.denim(c, i, dark=(.022, .034, .062), light=(.150, .200, .270), wear=.65, dirt=.25, seed=22)),
        top=dict(make="sweater", drape=dict(fabric="fleece", ease=.150, tucked=False, length=.665, neck=(.082, .072, .020), rib=(.055, .90), seed=7,
                            sleeve=dict(bicep=.41, elbow=.345, wrist=.275, cuff=.190, cuff_h=.055, extra=.018)),
                 material="cloth_shirt", extras=dict(sheen=.35), detail=("fleece", .27, .9),
                 paint=lambda c, i: C.fleece(c, i, dye=(.120, .030, .032), wear=.35, dirt=.07, seed=16)),
    ),
    # chambray work shirt hanging over a belly, khaki work trousers, thin hair
    "p03": dict(
        skin=dict(photo=ASIAN, paint=dict(tone=(.400, .245, .160), beard=.70, hair=(.030, .024, .020), dirt=.45, age=.6, seed=41)),
        eyes=dict(colour=(.060, .034, .016), inner=(.080, .045, .020), seed=6, bloodshot=.6),
        hair=dict(style="thin", colour=(.028, .023, .019), grey=.22, seed=41, tune=dict(recede=.75), brows=dict(count=240, thick=.9)),
        under=dict(colour=(.42, .42, .41)),
        belt=False,
        leather=dict(leather=(.105, .062, .034), lace=(.055, .045, .035), belt=(.030, .020, .012)),
        legs=dict(drape=dict(fabric="twill", length_extra=-.012, hem=.46, knee=.47, thigh_ease=.050, hip_ease=.050, seed=6), material="cloth_jeans", extras=dict(sheen=.2), detail=("canvas", .25, .7),
                  paint=lambda c, i: C.denim(c, i, dark=(.125, .092, .055), light=(.245, .195, .130), thread=(.24, .19, .12), wear=.35, dirt=.6, asset="rough_linen", tile_m=.25, twill=.3, whisker=.10, seed=32)),
        top=dict(drape=dict(fabric="shirting", collar={}, split=.070, ease=.150, tucked=False, length=.770, seed=13,
                            sleeve=dict(bicep=.455, elbow=.385, wrist=.300, cuff=.232, cuff_h=.062, extra=.014)),
                 sew=dict(pockets=("l", "r")), material="cloth_shirt", extras=dict(sheen=.22), detail=("denim", .30, .5), button=(.50, .48, .44),
                 paint=lambda c, i: C.shirting(c, i, dye=(.105, .150, .205), thread=(.40, .38, .34), wear=.6, dirt=.45, seed=24)),
    ),
    # black soft armour over a grey shirt, dark trousers
    "p04": dict(
        skin=dict(photo=AFRICAN, paint=dict(tone=(.105, .058, .036), beard=.55, hair=(.008, .007, .006), dirt=.2, age=.1, seed=51)),
        eyes=dict(colour=(.034, .018, .009), inner=(.045, .024, .011), seed=7),
        hair=dict(style="buzz", colour=(.010, .008, .007), grey=0, seed=51, curl=.05, brows=dict(count=230, thick=.9, length=.0070)),
        under=dict(colour=(.024, .024, .026)),
        vest=dict(dye=(.017, .018, .020), webbing=(.023, .024, .026), dirt=.25),
        leather=dict(dirt=.25, leather=(.022, .020, .019), lace=(.016, .015, .015), belt=(.014, .013, .012), thread=(.03, .03, .03)),
        legs=dict(drape=dict(fabric="twill", length_extra=-.010, hem=.42, knee=.43, thigh_ease=.038, hip_ease=.035, seed=8), material="cloth_jeans", extras=dict(sheen=.15), detail=("canvas", .25, .6),
                  paint=lambda c, i: C.denim(c, i, dark=(.013, .016, .022), light=(.050, .057, .068), thread=(.020, .023, .030), wear=.22, dirt=.3, asset="rough_linen", tile_m=.25, twill=.3, whisker=.08, seed=42)),
        top=dict(drape=dict(fabric="shirting", collar={}, split=.070, ease=.100, seed=15, sleeve=dict(bicep=.40, elbow=.345, wrist=.280, cuff=.212, cuff_h=.062, extra=.014)),
                 sew=dict(pockets=("l", "r")), material="cloth_shirt", extras=dict(sheen=.2), detail=("canvas", .22, .5), button=(.10, .10, .11),
                 paint=lambda c, i: C.shirting(c, i, dye=(.115, .122, .130), thread=(.16, .17, .18), wear=.25, dirt=.2, seed=34)),
    ),
    # dark green knit, brown trousers, grey hair and beard
    "p05": dict(
        skin=dict(photo=CAUC_OLD, paint=dict(tone=(.440, .262, .182), beard=.9, hair=(.20, .19, .18), dirt=.35, age=.95, seed=61, freckle=.8, scalp_dark=.75)),
        eyes=dict(colour=(.120, .150, .170), inner=(.150, .130, .080), seed=9, bloodshot=.7),
        hair=dict(style="swept", colour=(.070, .058, .048), grey=.72, seed=61, beard=dict(length=.0120, count=2300), brows=dict(count=260, thick=1.1, length=.0105)),
        belt=False,
        leather=dict(leather=(.120, .060, .026), lace=(.090, .060, .035), belt=(.060, .032, .016)),
        legs=dict(drape=dict(fabric="twill", length_extra=-.012, hem=.43, knee=.44, thigh_ease=.042, hip_ease=.040, seed=4), material="cloth_jeans", extras=dict(sheen=.22), detail=("canvas", .25, .7),
                  paint=lambda c, i: C.denim(c, i, dark=(.052, .034, .022), light=(.130, .092, .062), thread=(.10, .07, .045), wear=.40, dirt=.45, asset="rough_linen", tile_m=.25, twill=.3, whisker=.10, seed=52)),
        top=dict(make="sweater", drape=dict(fabric="fleece", ease=.160, tucked=False, length=.680, neck=(.080, .074, .020), rib=(.060, .96), seed=17,
                            sleeve=dict(bicep=.44, elbow=.375, wrist=.290, cuff=.205, cuff_h=.060, extra=.018)),
                 material="cloth_shirt", extras=dict(sheen=.4), detail=("fleece", .24, 1.0),
                 paint=lambda c, i: C.fleece(c, i, dye=(.026, .048, .034), heather=.5, wear=.55, dirt=.15, seed=26)),
    ),
}
