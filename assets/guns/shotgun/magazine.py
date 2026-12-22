"""Follower and spring of the tube."""
import dims as d
from kit import coil, lathe, tube_along

T = d.tube


def follower():
    """Cup of bright plastic, its rear face at 0."""
    n = T.follower_length
    s = lathe("z", [(0.0, 0), (0.05, 8.6), (0.5, 10.4), (1.6, 11.4), (6.2, 11.4), (6.6, 11.0), (n - 5.6, 11.0), (n - 5.2, 11.4), (n - 0.6, 11.4), (n, 10.9), (n, 9.4), (2.2, 9.4), (2.2, 0)], n=72)
    return (s - lathe("z", [(-1, 0), (-1, 4.2), (0.0, 4.0), (0.9, 2.4), (1.1, 0)], n=40)).paint("follower")


FREE = T.z_end - T.follower_z - T.follower_length
SOLID = T.solid


def spring(squeeze=0.0):
    """Stands in the front end of the tube and reaches back into the follower. From its front end."""
    long = FREE + (SOLID - FREE) * squeeze + 19.0
    return tube_along([(x, y, z - long) for x, y, z in coil(long, 34, 8.2, 0.62, n=18)], 0.62, 8).paint("spring")
