import { Engine } from './engine';
import type { FromWorker, ToWorker } from './protocol';

let engine: Engine | null = null;
const post = (m: FromWorker, move: Transferable[] = []) => (self as unknown as Worker).postMessage(m, move);

self.onmessage = async ({ data }: MessageEvent<ToWorker>) => {
  try {
    if ('setup' in data) {
      engine = await Engine.load(data.setup);
      post({ ready: { step: engine.step, tick: engine.tick, props: engine.props(), segments: engine.segments() } });
    } else if (engine) {
      const reply = engine.answer(data.ask);
      post({ reply }, [reply.data]);
    }
  } catch (e) { post({ failed: e instanceof Error ? `${e.message}\n${e.stack}` : String(e) }); }
};
