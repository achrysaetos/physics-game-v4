import { cpSync, createReadStream, existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { defineConfig, type Plugin } from 'vite';

const AREAS = path.resolve(import.meta.dirname, 'areas');
const TYPES: Record<string, string> = { '.json': 'application/json', '.glb': 'model/gltf-binary', '.webp': 'image/webp' };

/** Places beside the shop live in `areas/`, outside `public/`. The dev server has them all; a build only takes the ones it is asked for: `AREAS=street npm run build`. */
function areas(): Plugin {
  let out = '';
  return {
    name: 'areas',
    configResolved: (c) => { out = path.resolve(c.root, c.build.outDir); },
    configureServer: (s) => {
      s.middlewares.use('/areas', (req, res, next) => {
        const file = path.join(AREAS, path.normalize(decodeURIComponent(new URL(req.url ?? '/', 'http://x').pathname)));
        if (!existsSync(file) || !statSync(file).isFile()) { next(); return; }
        res.setHeader('content-type', TYPES[path.extname(file)] ?? 'application/octet-stream');
        createReadStream(file).pipe(res);
      });
    },
    closeBundle: () => { for (const id of process.env.AREAS?.split(',') ?? []) cpSync(path.join(AREAS, id), path.join(out, 'areas', id), { recursive: true }); },
  };
}

export default defineConfig({
  base: './',
  plugins: [areas()],
  server: { host: '127.0.0.1', port: 5173, fs: { allow: ['..', '/tmp/render'] } },
  build: {
    target: 'es2022',
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 2000,
    rollupOptions: { input: { game: 'index.html', render: 'render.html' } },
  },
});
