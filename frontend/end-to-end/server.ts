// A real backend of its own for one test: empty data, one account, its own sign-in limiter.
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, rm } from 'node:fs/promises';
import { createServer, type AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

export const USERNAME = 'alice';
export const DISPLAY_NAME = 'Alice';
export const PASSWORD = 'correct horse battery';

const frontend = join(import.meta.dirname, '..');
const targetDirectory = resolve(
  process.env.CARGO_TARGET_DIR ?? join(frontend, '..', 'backend', 'target'),
);
const executable = join(targetDirectory, 'debug', 'photodyssey');

async function freePort(): Promise<number> {
  const probe = createServer().listen(0, '127.0.0.1');
  await once(probe, 'listening');
  const { port } = probe.address() as AddressInfo;
  probe.close();
  await once(probe, 'close');
  return port;
}

export async function startServer(
  settings: Record<string, string> = {},
): Promise<{ url: string; stop: () => Promise<void> }> {
  const dataDirectory = await mkdtemp(join(tmpdir(), 'photodyssey-end-to-end-'));
  const port = await freePort();
  const url = `http://127.0.0.1:${String(port)}`;
  // Settings of the developer's own environment must not reach the tests.
  const inherited = Object.fromEntries(
    Object.entries(process.env).filter(([name]) => !name.startsWith('PHOTODYSSEY_')),
  );
  const environment = {
    ...inherited,
    PHOTODYSSEY_DATA_DIRECTORY: dataDirectory,
    PHOTODYSSEY_LISTEN_ADDRESS: `127.0.0.1:${String(port)}`,
    PHOTODYSSEY_ADMIN_BASE_URL: url,
    PHOTODYSSEY_FRONTEND_DIRECTORY: join(frontend, 'dist'),
    ...settings,
  };

  execFileSync(
    executable,
    [
      ...['account', 'create', '--username', USERNAME, '--display-name', DISPLAY_NAME],
      '--password-from-standard-input',
    ],
    {
      cwd: dataDirectory,
      env: environment,
      input: `${PASSWORD}\n`,
      stdio: ['pipe', 'ignore', 'pipe'],
    },
  );

  const server = spawn(executable, ['serve'], {
    // Away from the repository, whose `.env` would be read.
    cwd: dataDirectory,
    env: environment,
    stdio: 'ignore',
  });
  const exited = once(server, 'exit');
  const stop = async () => {
    if (server.exitCode === null) server.kill('SIGTERM');
    await exited;
    await rm(dataDirectory, { recursive: true, force: true });
  };

  const deadline = Date.now() + 10_000;
  for (;;) {
    const healthy = await fetch(`${url}/api/health`).then(
      (response) => response.ok,
      () => false,
    );
    if (healthy) return { url, stop };
    if (server.exitCode !== null || Date.now() > deadline) {
      await stop();
      throw new Error('The backend did not start');
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}
