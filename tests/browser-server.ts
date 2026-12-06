// Ephemeral, loopback-only real PostgreSQL + Rust API fixture for Playwright browser E2E tests.
// Never connect this to a production database.
import EmbeddedPostgres from 'embedded-postgres';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { randomUUID } from 'node:crypto';
import { spawn } from 'node:child_process';

function freePort(): Promise<number> {
  return new Promise((resolvePort, reject) => {
    const server = createServer();
    server.unref();
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      const port = typeof address === 'object' && address ? address.port : 55438;
      server.close(() => resolvePort(port));
    });
  });
}

const dbPort = await freePort();
const db = new EmbeddedPostgres({
  databaseDir: join(tmpdir(), `gameeval-browser-pg-${randomUUID()}`),
  port: dbPort,
  user: 'postgres',
  password: 'browser-test-only',
  persistent: false,
  postgresFlags: ['-h', '127.0.0.1'],
  onLog: () => {},
});

await db.initialise();
await db.start();

const env = {
  ...process.env,
  DATABASE_URL: `postgres://postgres:browser-test-only@127.0.0.1:${dbPort}/postgres`,
  AUTH_SECRET: 'browser-test-secret-at-least-32-characters',
  APP_URL: 'http://127.0.0.1:3000',
  HOST: '127.0.0.1',
  PORT: '3000',
  NODE_ENV: 'test',
  ACCESS_MODE: 'public',
  STATIC_ROOT: resolve('dist'),
};

const binary = resolve(
  'backend',
  'target',
  'debug',
  process.platform === 'win32' ? 'game-eval-studio-server.exe' : 'game-eval-studio-server',
);

const runStep = (cmd: string, args: string[], stdinPayload?: string) =>
  new Promise<void>((resolveDone, reject) => {
    const child = spawn(cmd, args, { env, stdio: ['pipe', 'inherit', 'inherit'] });
    child.on('error', reject);
    child.on('exit', code => (code === 0 ? resolveDone() : reject(new Error(`${cmd} ${args.join(' ')} exited ${code}`))));
    if (stdinPayload !== undefined) child.stdin.end(stdinPayload);
    else child.stdin.end();
  });

await runStep('cargo', ['build', '--manifest-path', 'backend/Cargo.toml', '--bin', 'game-eval-studio-server']);
await runStep(binary, ['migrate']);
await runStep(
  binary,
  ['admin'],
  JSON.stringify({ email: 'admin@example.test', name: '管理员', password: 'browser-test-password-739' }),
);

const server = spawn(binary, ['serve'], { env, stdio: 'inherit' });
const cleanup = async () => {
  server.kill();
  await db.stop();
  process.exit(0);
};
for (const signal of ['SIGINT', 'SIGTERM'] as const) {
  process.once(signal, () => void cleanup());
}
server.on('exit', async code => {
  await db.stop();
  process.exit(code ?? 0);
});
