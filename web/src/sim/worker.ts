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
      post({ reply }, [reply.data, reply.spare].filter((b) => b !== null));
      void ahead(engine);
    }
  } catch (e) { post({ failed: e instanceof Error ? `${e.message}\n${e.stack}` : String(e) }); }
};

const gap = new MessageChannel();
let working = false;
/** Between questions, gets ready what comes next when looking back. New questions slip in after every bite. */
async function ahead(e: Engine): Promise<void> {
  if (working) return;
  working = true;
  while (e.idle()) await new Promise<void>((go) => { gap.port1.onmessage = () => go(); gap.port2.postMessage(0); });
  working = false;
}
