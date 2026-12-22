/** Counts what the page asks of graphics memory. Must be loaded before the canvas gets its context. */
interface Held { bytes: number; what: string }
const P = WebGL2RenderingContext.prototype, held = new Map<object, Held>();
const bound = new Map<string, object | null>();
let unit: number = P.TEXTURE0;

/** Bytes a texel, by sized or unsized internal format. Block-compressed formats take 16 bytes for 4x4 texels. */
const TEXEL: Record<string, number> = {
  R8: 1, RG8: 2, RGB8: 4, SRGB8: 4, RGBA8: 4, SRGB8_ALPHA8: 4, R16F: 2, RG16F: 4, RGB16F: 8, RGBA16F: 8, R32F: 4, RG32F: 8, RGBA32F: 16, RGBA32UI: 16, R11F_G11F_B10F: 4,
  DEPTH_COMPONENT16: 2, DEPTH_COMPONENT24: 4, DEPTH_COMPONENT32F: 4, RGBA: 4, RGB: 4, RED: 1,
};
const NAMES = new Map(Object.keys(TEXEL).map((k) => [(P as unknown as Record<string, number>)[k], k]));
const size = (format: number, w: number, h: number, d: number, levels: number) => {
  const name = NAMES.get(format) ?? 'packed'; let n = 0;
  for (let l = 0; l < levels; l++) { const a = Math.max(1, w >> l), b = Math.max(1, h >> l); n += name === 'packed' ? Math.ceil(a / 4) * Math.ceil(b / 4) * 16 : a * b * TEXEL[name]!; }
  return { bytes: n * d, what: `${w}x${h}${d > 1 ? `x${d}` : ''} ${name}` };
};

function wrap<K extends keyof WebGL2RenderingContext>(name: K, before: (args: number[] & unknown[]) => void): void {
  const was = P[name] as (...a: unknown[]) => unknown;
  (P as unknown as Record<string, unknown>)[name] = function (this: unknown, ...a: unknown[]) { before(a as number[] & unknown[]); return was.apply(this, a); };
}
const texture = (target: number) => {
  const face = target >= P.TEXTURE_CUBE_MAP_POSITIVE_X && target <= P.TEXTURE_CUBE_MAP_NEGATIVE_Z;
  return { at: bound.get(`${unit}|${face ? P.TEXTURE_CUBE_MAP : target}`), cube: face || target === P.TEXTURE_CUBE_MAP };
};
wrap('activeTexture', ([u]) => { unit = u!; });
wrap('bindTexture', ([t, x]) => { bound.set(`${unit}|${t}`, x as unknown as object); });
wrap('bindBuffer', ([t, x]) => { bound.set(`buffer|${t}`, x as unknown as object); });
wrap('bindRenderbuffer', ([, x]) => { bound.set('render', x as unknown as object); });
wrap('texStorage2D', ([t, levels, f, w, h]) => { const { at, cube } = texture(t!); if (at) held.set(at, size(f!, w!, h!, cube ? 6 : 1, levels!)); });
wrap('texStorage3D', ([t, levels, f, w, h, d]) => { const { at } = texture(t!); if (at) held.set(at, size(f!, w!, h!, d!, levels!)); });
wrap('texImage2D', (a) => { const { at, cube } = texture(a[0]!); if (at && a[1] === 0 && a.length >= 9) held.set(at, size(a[2]!, a[3]!, a[4]!, cube ? 6 : 1, 1)); });
wrap('renderbufferStorage', ([, f, w, h]) => { const at = bound.get('render'); if (at) held.set(at, size(f!, w!, h!, 1, 1)); });
wrap('bufferData', (a) => { const at = bound.get(`buffer|${a[0]}`), d = a[1] as unknown as number | ArrayBufferView; if (at) held.set(at, { bytes: typeof d === 'number' ? d : d?.byteLength ?? 0, what: 'buffers' }); });
for (const name of ['deleteTexture', 'deleteBuffer', 'deleteRenderbuffer'] as const) wrap(name, ([x]) => { held.delete(x as unknown as object); });

/** The biggest kinds first, in megabytes. */
export function memory(): string {
  const sums = new Map<string, { n: number; bytes: number }>(); let all = 0;
  for (const { bytes, what } of held.values()) { const s = sums.get(what) ?? { n: 0, bytes: 0 }; s.n++; s.bytes += bytes; all += bytes; sums.set(what, s); }
  return `memory ${(all / 1e6).toFixed(0)} MB: ` + [...sums].sort((a, b) => b[1].bytes - a[1].bytes).slice(0, 30).map(([k, s]) => `${s.n} of ${k} ${(s.bytes / 1e6).toFixed(1)}`).join(', ');
}
