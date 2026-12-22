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
    "p01": {**both(eyes__SIDE_eye_height2_incr=0.18, eyes__SIDE_eye_height1_incr=0.10, eyes__SIDE_eye_height3_incr=0.12, eyes__SIDE_eye_scale_incr=0.12,
                   eyes__SIDE_eye_bag_incr=0.25, cheek__SIDE_cheek_bones_incr=0.2, ears__SIDE_ear_wing_incr=0.25),
            "mouth/mouth-scale-horiz-incr": 0.45, "mouth/mouth-lowerlip-volume-incr": 0.3, "mouth/mouth-upperlip-height-incr": 0.2,
            "nose/nose-hump-incr": 0.18, "nose/nose-width2-incr": 0.2, "nose/nose-scale-vert-decr": 0.15, "chin/chin-width-incr": 0.25,
            "chin/chin-height-incr": 0.2, "asym/asym-nose-1-l": 0.35, "asym/asym-eye-2-r": 0.4, "asym/asym-mouth-1-l": 0.35,
            "asym/asym-brown-1-r": 0.4, "asym/asym-jaw-1-l": 0.3},
    "p02": {**both(eyes__SIDE_eye_height2_incr=0.10, cheek__SIDE_cheek_bones_incr=0.35, eyes__SIDE_eye_bag_incr=0.10),
            "head/head-oval": 0.35, "mouth/mouth-upperlip-volume-incr": 0.25, "nose/nose-point-width-incr": 0.2, "chin/chin-width-decr": 0.15,
            "asym/asym-nose-2-r": 0.3, "asym/asym-eye-3-l": 0.35, "asym/asym-mouth-2-r": 0.3, "asym/asym-brown-2-l": 0.35, "asym/asym-jaw-2-r": 0.25},
    "p03": {**both(eyes__SIDE_eye_bag_incr=0.45, eyes__SIDE_eye_height2_decr=0.20, eyes__SIDE_eye_epicanthus_in=0.30, cheek__SIDE_cheek_volume_incr=0.5, ears__SIDE_ear_lobe_incr=0.5),
            "head/head-round": 0.45, "head/head-fat-incr": 0.45, "nose/nose-volume-incr": 0.35, "nose/nose-width3-incr": 0.3, "chin/chin-jaw-drop-incr": 0.2,
            "forehead/forehead-scale-vert-incr": 0.25, "asym/asym-nose-3-l": 0.35, "asym/asym-eye-1-r": 0.35, "asym/asym-mouth-1-r": 0.35, "asym/asym-jaw-3-l": 0.3,
            "asym/asym-ear-1-r": 0.4},
    "p04": {**both(cheek__SIDE_cheek_bones_incr=0.45, cheek__SIDE_cheek_volume_decr=0.3, eyes__SIDE_eye_height2_incr=0.08, ears__SIDE_ear_scale_decr=0.2),
            "head/head-rectangular": 0.35, "nose/nose-flaring-incr": 0.2, "chin/chin-prominent-incr": 0.3, "mouth/mouth-lowerlip-volume-incr": 0.2,
            "forehead/forehead-nubian-incr": 0.2, "asym/asym-nose-4-r": 0.3, "asym/asym-eye-4-l": 0.3, "asym/asym-mouth-2-l": 0.35, "asym/asym-brown-1-l": 0.35, "asym/asym-jaw-1-r": 0.3},
    "p05": {**both(eyes__SIDE_eye_bag_incr=0.6, eyes__SIDE_eye_height2_decr=0.15, eyes__SIDE_eye_eyefold_down=0.35, cheek__SIDE_cheek_volume_decr=0.35, cheek__SIDE_cheek_trans_down=0.3,
                   ears__SIDE_ear_scale_incr=0.45, ears__SIDE_ear_lobe_incr=0.5),
            "nose/nose-scale-vert-incr": 0.25, "nose/nose-hump-incr": 0.35, "nose/nose-point-down": 0.3, "mouth/mouth-laugh-lines-in": 0.6, "mouth/mouth-upperlip-volume-decr": 0.3,
            "head/head-triangular": 0.2, "eyebrows/eyebrows-trans-down": 0.3, "asym/asym-nose-1-r": 0.4, "asym/asym-eye-5-l": 0.35, "asym/asym-mouth-1-l": 0.4, "asym/asym-jaw-2-l": 0.3,
            "asym/asym-ear-3-l": 0.4},
    "shooter": {**both(cheek__SIDE_cheek_bones_incr=0.3, eyes__SIDE_eye_height2_decr=0.08, eyes__SIDE_eye_push2_in=0.2, ears__SIDE_ear_wing_decr=0.2),
                "head/head-square": 0.35, "chin/chin-prominent-incr": 0.35, "chin/chin-cleft-incr": 0.15, "nose/nose-scale-depth-incr": 0.2, "nose/nose-width1-decr": 0.2,
                "eyebrows/eyebrows-trans-down": 0.45, "mouth/mouth-scale-horiz-incr": 0.2, "mouth/mouth-upperlip-volume-decr": 0.2, "asym/asym-nose-2-l": 0.35, "asym/asym-eye-2-l": 0.35,
                "asym/asym-mouth-2-r": 0.3, "asym/asym-brown-2-r": 0.35, "asym/asym-jaw-2-l": 0.3},
}

PEOPLE = {
    "p01": dict(limbs=MALE, sex="m", height=1.80, mass=82.0, gender=1.0, age=0.60, muscle=0.72, proportions=0.55,
                race=dict(caucasian=1.0), details={}, face=FACES["p01"]),
    "p02": dict(limbs=FEMALE, sex="f", height=1.65, mass=62.0, gender=0.0, age=0.56, muscle=0.36, proportions=0.50, cup=0.45,
                race=dict(african=0.75, caucasian=0.25), details={}, face=FACES["p02"]),
    "p03": dict(limbs=MALE, sex="m", height=1.76, mass=105.0, gender=1.0, age=0.66, muscle=HEAVY, proportions=0.40,
                race=dict(caucasian=0.6, asian=0.4), details={"stomach/stomach-tone-decr": 0.6, "stomach/stomach-pregnant-incr": 0.22, "neck/neck-double-incr": 0.5}, face=FACES["p03"]),
    "p04": dict(limbs=LONG, sex="m", height=1.92, mass=78.0, gender=1.0, age=0.53, muscle=0.50, proportions=0.55, fly=.45,
                race=dict(african=1.0), details={}, face=FACES["p04"]),
    "p05": dict(limbs=MALE, sex="m", height=1.70, mass=74.0, gender=1.0, age=0.90, muscle=SOFT, proportions=0.45,
                race=dict(caucasian=1.0), details={"stomach/stomach-tone-decr": 0.5, "stomach/stomach-pregnant-incr": 0.08}, face=FACES["p05"]),
    "shooter": dict(limbs=MALE, sex="m", height=1.78, mass=79.0, gender=1.0, age=0.54, muscle=0.66, proportions=0.60,
                race=dict(caucasian=0.55, asian=0.20, african=0.25), details={}, face=FACES["shooter"]),
}

SOLE = 0.028  # boot sole under the bare heel, so a 1.80 m man stands 1.828 m tall
DENSITY = 1000.0  # kg/m3, whole body with air in the lungs
