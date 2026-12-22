vec3 unsquash(vec3 c) { return c / max(1.0 - luma(c), 0.004); }
