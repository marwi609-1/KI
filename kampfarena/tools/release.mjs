// Baut die App für den Webserver: dist/ mit allen Dateien und Offline-Speicher (sw.js),
// dazu denselben Inhalt als dist-webseite.tar.gz.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { extname, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const types = {
  '.html': 'text/html; charset=utf-8', '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.png': 'image/png',
  '.woff2': 'font/woff2', '.webmanifest': 'application/manifest+json', '.txt': 'text/plain; charset=utf-8',
};

// Schreibt sw.js mit den Prüfsummen aller Dateien in diesem Ordner.
export function pack(dist) {
  rmSync(join(dist, 'sw.js'), { force: true });
  const list = readdirSync(dist, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => join(f.parentPath, f.name)).sort();
  const files = Object.fromEntries(list.map((path) => {
    const data = readFileSync(path);
    return [relative(dist, path).split(sep).join('/'), [createHash('sha256').update(data).digest('hex'), data.length, types[extname(path)] ?? 'application/octet-stream']];
  }));
  const template = readFileSync(new URL('sw.js', import.meta.url), 'utf8'), marker = 'const FILES = {};';
  if (!template.includes(marker)) throw new Error('Platz für die Dateiliste fehlt in tools/sw.js');
  writeFileSync(join(dist, 'sw.js'), template.replace(marker, () => `const FILES = ${JSON.stringify(files)};`));
  return files;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dist = join(root, 'dist');
  rmSync(dist, { recursive: true, force: true });
  mkdirSync(dist);
  for (const item of ['index.html', 'style.css', 'manifest.webmanifest', 'src', 'vendor', 'fonts', 'icons']) cpSync(join(root, item), join(dist, item), { recursive: true });
  const files = pack(dist), kb = Object.values(files).reduce((s, [, size]) => s + size, 0) / 1024;
  execFileSync('tar', ['-czf', join(root, 'dist-webseite.tar.gz'), '-C', dist, '.']);
  console.log(`Fertig: dist/ und dist-webseite.tar.gz, ${Object.keys(files).length + 1} Dateien, ${Math.round(kb)} KB`);
}
