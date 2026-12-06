// Starts an ephemeral local PostgreSQL 16 instance and runs the Rust integration test suite.
import EmbeddedPostgres from 'embedded-postgres';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { randomUUID } from 'node:crypto';
import { spawn } from 'node:child_process';

function freePort() {
  return new Promise((resolvePort, reject) => {
    const server = createServer();
    server.unref();
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      const port = typeof address === 'object' && address ? address.port : 55439;
      server.close(() => resolvePort(port));
    });
  });
}

const port = await freePort();
const databaseDir = join(tmpdir(), `gameeval-rust-pg-${randomUUID()}`);
const db = new EmbeddedPostgres({
  databaseDir,
  port,
  user: 'postgres',
  password: 'local-test-only',
  persistent: false,
  postgresFlags: ['-h', '127.0.0.1'],
  onLog: () => {},
});

await db.initialise();
await db.start();

const databaseUrl = `postgres://postgres:local-test-only@127.0.0.1:${port}/postgres`;
let exitCode = 1;
try {
  exitCode = await new Promise((resolveExit, reject) => {
    const child = spawn('cargo', ['test', '--manifest-path', 'backend/Cargo.toml', '--', '--nocapture'], {
      env: { ...process.env, TEST_DATABASE_URL: databaseUrl },
      stdio: 'inherit',
    });
    child.on('error', reject);
    child.on('exit', code => resolveExit(code ?? 1));
  });
} finally {
  await db.stop();
}
process.exit(exitCode);
