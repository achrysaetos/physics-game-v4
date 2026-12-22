// Holds back large bright areas, as a printer burns in a window: where the light is a stop above white paper in the shade it is
// drawn in to a quarter. It goes by the light and not by the brightness, so a dark thing in the sun stays as dark beside the floor.
const float KNEE = 1.0, SLOPE = 0.26;
float over(float light) { return min(log2(1.0 + exp2(3.0 * (light - KNEE))) / 3.0, 3.6); }   // whatever outshines plaster in the sun is a light, and stays one
/** Log2 of the light, held back, that a picture of the whole room has in its middle. */
const float REST = 0.15;
