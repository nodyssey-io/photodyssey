import { execFileSync } from 'node:child_process';
import { join } from 'node:path';

/** Builds what the tests run. Both builds are incremental. */
export default function globalSetup(): void {
  const frontend = join(import.meta.dirname, '..');
  execFileSync('cargo', ['build'], {
    cwd: join(frontend, '..', 'backend'),
    env: { ...process.env, SQLX_OFFLINE: 'true' },
    stdio: 'inherit',
  });
  execFileSync('npm', ['run', 'build:pages'], { cwd: frontend, stdio: 'inherit' });
}
