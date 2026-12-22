"""Where the contacts of the mechanisms happen: name in spec/<gun>.json -> part -> (place in the gun's own frame, mm; outward normal).

The surface point nearest to the place, facing the normal, is taken; parts are drawn at rest with the slide or carrier closed.
A contact has two sides, so most names appear under two parts."""

X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
x, y, z = (-1, 0, 0), (0, -1, 0), (0, 0, -1)
UP = (0, 0.951, 0.309)
DOWN = (0, -0.951, -0.309)

PISTOL = {
    "sear_break": {"sear": ((0, -32.6, -51.3), Y), "hammer": ((0, -35, -58), y)},
    "hammer_firing_pin": {"firing_pin": ((0, 0, -61.2), z), "hammer": ((0, 0, -60), Z)},
    "hammer_slide": {"hammer": ((0, 5, -60), Z), "slide": ((0, 5, -60), z)},
    "hammer_cock": {"sear": ((0, -32.6, -51.3), Y), "hammer": ((0, -35, -58), y)},
    "hammer_half_cock": {"sear": ((0, -32.6, -51.3), Y), "hammer": ((0, -34, -53), y)},
    "hammer_rear_stop": {"hammer": ((0, -24, -66), z), "frame": ((0, -26, -72), Z)},
    "firing_pin_primer": {"firing_pin": ((0, 0, -1.6), Z)},
    "firing_pin_return": {"firing_pin": ((2.9, 0, -52), Z), "slide": ((3, 0, -58), z)},
    "slide_unlock": {"slide": ((0, 10, 33.5), z), "barrel": ((0, 9, 33.5), Z)},
    "barrel_stop": {"barrel": ((0, -17, 12), z), "frame": ((0, -18, 10), Z)},
    "slide_rear_stop": {"slide": ((0, -18, 95), z), "frame": ((0, -17, 22), Z), "guide_rod": ((0, -15.2, 22.5), z)},
    "slide_battery": {"slide": ((0, 6, -0.6), Z), "barrel": ((0, 7.5, -0.6), z)},
    "locking_lugs": {"barrel": ((0, 9, 33.5), Z), "slide": ((0, 10, 33.5), z)},
    "barrel_under_slide": {"barrel": ((0, 9, 8), Y), "slide": ((0, 8, -8), y)},
    "breech_round": {"slide": ((3, 0, 0), Z)},
    "round_stripped": {"magazine": ((6, -8, -28), Y)},
    "round_feed_ramp": {"barrel": ((0, -9.5, 3.5), (0, 0.67, -0.74))},
    "round_chamber": {"barrel": ((4.9, 0, 19), z)},
    "extractor_snap": {"extractor": ((-4.3, -0.8, 2.2), X)},
    "extractor_rest": {"extractor": ((-12, -0.8, -15), x), "slide": ((-11, -0.8, -24), x)},
    "case_ejector": {"ejector": ((3.4, -6.2, -36.8), Z), "frame": ((3.4, -12, -45), Y)},
    "case_port": {"slide": ((-11.8, 6, 32), x), "barrel": ((-7, 5, 15), x)},
    "slide_slide_stop": {"slide_stop": ((11, -14.2, -10), Z), "slide": ((11, -12.5, 33), z)},
    "slide_stop_up": {"slide_stop": ((11, -13, -10), Y), "slide": ((11, -13, 0), y)},
    "slide_stop_down": {"slide_stop": ((11, -20, -20), y), "frame": ((14, -21, -15), Y)},
    "follower_stop": {"follower": ((0, -10, -27), Y), "magazine": ((6, -8, -28), y)},
    "follower_slide_stop": {"follower": ((7, -12, -12), Y), "slide_stop": ((6.2, -21.2, -12), y)},
    "magazine_seat": {"magazine": ((0, -114, -58), UP), "frame": ((0, -120, -60), DOWN)},
    "magazine_latch": {"mag_catch": ((-12, -44, -15), x), "magazine": ((-3, -44, -19), Z), "frame": ((-14, -44, -15), x)},
    "magazine_release": {"mag_catch": ((16, -44, -15), X), "magazine": ((-3, -44, -19), Z)},
    "trigger_reset": {"trigger_bar": ((-10, -16, -58), Y), "sear": ((-9, -36, -60), y)},
    "trigger_rear_stop": {"trigger": ((0, -48, 13), z), "frame": ((0, -36, 4), Z)},
    "trigger_front_stop": {"trigger": ((0, -20, 22), Z), "frame": ((0, -22, 28), z)},
    "disconnector": {"disconnector": ((-10.8, -13, -39), Y), "slide": ((-10.8, -12.5, -39), y), "trigger_bar": ((-11, -16, -39), Y)},
    "decocker": {"decocker": ((15, -31, -50), y), "frame": ((14, -34, -45), X)},
    "rounds_rattle": {"magazine": ((10, -60, -50), X)},
    "trigger_bar_sear": {"trigger_bar": ((-10, -20, -60), z), "sear": ((-9, -32, -60), Z)},
    "trigger_bar_hammer": {"trigger_bar": ((-10, -17, -60), z), "hammer": ((-3.9, -27, -50), x)},
}

CARBINE = {
    "sear_break": {"trigger": ((0, -40, -88), Z), "hammer": ((0, -41.9, -87), y)},
    "hammer_firing_pin": {"firing_pin": ((0, 0, -90.9), z), "hammer": ((0, 0, -88), Z)},
    "hammer_slide": {"hammer": ((0, 5, -90), Y), "carrier": ((0, -10.5, -120), y)},
    "hammer_cock": {"trigger": ((0, -40, -88), Z), "hammer": ((0, -41.9, -87), y)},
    "hammer_rear_stop": {"hammer": ((0, -18, -98), z), "frame": ((0, -26, -112), Y)},
    "firing_pin_primer": {"firing_pin": ((0, 0, -1.6), Z)},
    "firing_pin_return": {"firing_pin": ((3.2, 0, -84), Z), "bolt": ((3, 0, -66), z), "carrier": ((4, 0, -88), z)},
    "breech_round": {"bolt": ((3, 0, 0), Z)},
    "round_stripped": {"magazine": ((8, -9, -60), Y)},
    "round_feed_ramp": {"barrel": ((0, -12, -8), (0, 0.5, -0.86))},
    "round_chamber": {"barrel": ((4.6, 0, 37), z)},
    "extractor_snap": {"extractor": ((-4.1, 0.4, 2.4), X)},
    "extractor_rest": {"extractor": ((-9.2, 0.4, -14), x), "bolt": ((-8, 0.4, -18), x)},
    "case_ejector": {"ejector": ((3.2, -1.5, 3.4), Z)},
    "case_port": {"frame": ((-26, 2, -81), x), "cover": ((-17, 0, -30), x)},
    "follower_stop": {"follower": ((0, -9, -50), Y), "magazine": ((8, -9, -50), y)},
    "magazine_seat": {"magazine": ((0, -72, 0), Y), "frame": ((0, -72, -10), y)},
    "magazine_latch": {"mag_catch": ((14, -50, -80), X), "magazine": ((-12, -50, -60), x), "frame": ((-14, -50, -60), x)},
    "magazine_release": {"mag_catch": ((-16.8, -50, -86), x), "magazine": ((-12, -50, -60), x)},
    "trigger_rear_stop": {"trigger": ((0, -44, -124), y), "frame": ((0, -48, -120), Y)},
    "trigger_front_stop": {"trigger": ((0, -36, -120), Y), "frame": ((0, -48, -100), Y)},
    "rounds_rattle": {"magazine": ((12, -100, -40), X)},
    "carrier_battery": {"carrier": ((0, 12, -20.5), Z), "barrel": ((0, 12, -12.5), z)},
    "bolt_cam": {"bolt": ((0, 12, -40), Y), "carrier": ((6, 10, -40), X)},
    "carrier_bolt": {"carrier": ((0, 8, -20.5), Z), "bolt": ((0, 7, -12), z)},
    "bolt_lugs": {"bolt": ((9, 0, -6), z), "barrel": ((10, 0, -5), Z)},
    "bolt_home": {"bolt": ((7.5, 0, 2.6), Z), "barrel": ((8, 0, 3), z)},
    "bolt_turn": {"bolt": ((9.5, 0, -2), X), "barrel": ((10, 4, -8), x)},
    "bolt_guide": {"bolt": ((3, 13, -40), X), "frame": ((4, 16, -40), y)},
    "piston_carrier": {"piston": ((0, 21.5, -3.6), z), "carrier": ((0, 21.5, -4), Z)},
    "piston_rear_stop": {"piston": ((0, 27, 30), z), "barrel": ((0, 27, 30), Z)},
    "piston_front_stop": {"piston": ((0, 21.5, 236), Z), "barrel": ((0, 21.5, 238), z)},
    "gas_vent": {"piston": ((0, 21.5, 236), Z)},
    "buffer_carrier": {"buffer": ((0, 0, -180.5), Z), "carrier": ((0, 0, -174.5), z)},
    "buffer_rear_stop": {"buffer": ((0, 0, -257), z), "frame": ((0, 0, -352), Z)},
    "buffer_weights": {"buffer": ((0, 0, -257), z)},
    "hammer_disconnector": {"disconnector": ((0, -28, -101), Z), "hammer": ((0, -18, -98), z)},
    "disconnector_rest": {"disconnector": ((0, -42, -105), y), "trigger": ((0, -37, -108), Y)},
    "safety_stop": {"safety": ((0, -33, -122), Y), "frame": ((16, -37, -122), X)},
    "bolt_on_catch": {"bolt_catch": ((5, -9, -82), Z), "bolt": ((5, -8, 2), Z)},
    "bolt_catch_up": {"bolt_catch": ((5, -6.4, -83), Y), "bolt": ((3, -9.6, -20), y)},
    "bolt_catch_down": {"bolt_catch": ((8, -28, -83), y), "frame": ((16, -25, -83), X)},
    "follower_bolt_catch": {"follower": ((7, -9, -75), Y), "bolt_catch": ((5, -14, -83), y)},
    "handle_front_stop": {"handle": ((0, 22, -0.4), Z), "frame": ((0, 28, 0), z)},
    "handle_rear_stop": {"handle": ((8, 19, -200), Z), "frame": ((0, 22, -178), z)},
    "handle_carrier": {"handle": ((0, 18, -20), y), "carrier": ((0, 24, -10), Z)},
    "handle_latch": {"handle": ((12, 22, -199), X), "frame": ((14, 20, -180), X)},
    "cover_latch": {"cover": ((-14, 12, -45), X), "frame": ((-16, 13, -45), x)},
    "cover_open": {"cover": ((-17, 11, -45), x), "frame": ((-16, -14, -45), x)},
    "ejector_stop": {"ejector": ((3.2, -1.5, -11.8), z), "bolt": ((3, -1.5, -15), Z)},
}

# On a cartridge or its case: z runs from the head to the mouth.
ROUND = {
    "firing_pin_primer": ((0, 0, 0), z),
    "breech_round": ((3.8, 0, 0), z),
    "case_ejector": ((-4.2, 0, 0.4), z),
    "extractor_snap": ((4.9, 0, 1.0), X),
}


def of_part(gun, part):
    table = {"pistol": PISTOL, "carbine": CARBINE}[gun]
    return [(name, *sides[part]) for name, sides in table.items() if part in sides]


def of_round(length, mouth):
    return [(k, *v) for k, v in ROUND.items()] + [
        ("round_feed_ramp", (0, -mouth, length), (0, -0.6, 0.8)), ("round_chamber", (mouth, 0, length), Z),
        ("case_port", (-mouth, 0, 0.93 * length), x), ("round_stripped", (4.8, 0, 0.3 * length), X), ("rounds_rattle", (0, 4.8, 0.55 * length), Y)]
