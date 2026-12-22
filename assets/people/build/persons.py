"""Who the people are: MakeHuman sliders, then what each one is measured to be.

`height` (bare stature, m) and `mass` (kg, naked) are hit exactly by solving the two macro sliders.
"""

HEAVY = {"minmuscle": 0.6, "maxmuscle": 0.4}  # the averagemuscle targets top out near 76 kg
SOFT = {"minmuscle": 0.4, "averagemuscle": 0.4, "maxmuscle": 0.2}

# Limb lengths between joint centres as fractions of stature (de Leva 1996, rounded).
MALE = dict(uarm=0.162, farm=0.154, thigh=0.243, shank=0.247)
FEMALE = dict(uarm=0.159, farm=0.151, thigh=0.241, shank=0.246)
LONG = dict(uarm=0.166, farm=0.161, thigh=0.249, shank=0.254)

def both(**k):
    """Targets that exist once per side, applied to both."""
    return {f"{t.replace('__', '/').replace('SIDE', s)}".replace("_", "-").replace("/-", "/"): w for t, w in k.items() for s in "lr"}


FACES = {
    "p01": {**both(eyes__SIDE_eye_height2_incr=0.55, eyes__SIDE_eye_height1_incr=0.35, eyes__SIDE_eye_height3_incr=0.3, eyes__SIDE_eye_scale_incr=0.12,
                   eyes__SIDE_eye_bag_incr=0.25, cheek__SIDE_cheek_bones_incr=0.2, ears__SIDE_ear_wing_incr=0.25),
            "mouth/mouth-scale-horiz-incr": 0.45, "mouth/mouth-lowerlip-volume-incr": 0.3, "mouth/mouth-upperlip-height-incr": 0.2,
            "nose/nose-hump-incr": 0.18, "nose/nose-width2-incr": 0.2, "nose/nose-scale-vert-decr": 0.15, "chin/chin-width-incr": 0.25,
            "chin/chin-height-incr": 0.2, "asym/asym-nose-1-l": 0.35, "asym/asym-eye-2-r": 0.4, "asym/asym-mouth-1-l": 0.35,
            "asym/asym-brown-1-r": 0.4, "asym/asym-jaw-1-l": 0.3},
}

PEOPLE = {
    "p01": dict(limbs=MALE, sex="m", height=1.80, mass=82.0, gender=1.0, age=0.60, muscle=0.72, proportions=0.55,
                race=dict(caucasian=1.0), details={}, face=FACES["p01"]),
    "p02": dict(limbs=FEMALE, sex="f", height=1.65, mass=62.0, gender=0.0, age=0.56, muscle=0.36, proportions=0.50, cup=0.45,
                race=dict(african=0.75, caucasian=0.25), details={}),
    "p03": dict(limbs=MALE, sex="m", height=1.76, mass=105.0, gender=1.0, age=0.66, muscle=HEAVY, proportions=0.40,
                race=dict(caucasian=0.6, asian=0.4), details={"stomach/stomach-tone-decr": 0.6, "stomach/stomach-pregnant-incr": 0.22, "neck/neck-double-incr": 0.5}),
    "p04": dict(limbs=LONG, sex="m", height=1.92, mass=78.0, gender=1.0, age=0.53, muscle=0.50, proportions=0.55,
                race=dict(african=1.0), details={}),
    "p05": dict(limbs=MALE, sex="m", height=1.70, mass=74.0, gender=1.0, age=0.90, muscle=SOFT, proportions=0.45,
                race=dict(caucasian=1.0), details={"stomach/stomach-tone-decr": 0.5, "stomach/stomach-pregnant-incr": 0.08}),
}

SOLE = 0.028  # boot sole under the bare heel, so a 1.80 m man stands 1.828 m tall
DENSITY = 1000.0  # kg/m3, whole body with air in the lungs
