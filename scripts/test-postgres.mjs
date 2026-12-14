// `npm run test:postgres [-- cargo test arguments]`: the tests on PostgreSQL, in a Docker container
// that stays up for the next run (scripts/lib/test-postgres.mjs). `docker rm -f
// crustalis-test-postgres` removes it.

import { spawnSync } from 'node:child_process';
import { testPostgres } from './lib/test-postgres.mjs';

const url = testPostgres();
console.log(`Testing on ${url}`);
const args = ['test', ...process.argv.slice(2)];
const options = { stdio: 'inherit', env: { ...process.env, TEST_DATABASE_URL: url } };
// Windows needs a shell to find cargo's shims; Node warns about an argument list with one.
const result =
    process.platform === 'win32'
        ? spawnSync(['cargo', ...args].map((arg) => (/^[\w@%+=:,./-]+$/.test(arg) ? arg : `"${arg}"`)).join(' '), {
              ...options,
              shell: true,
          })
        : spawnSync('cargo', args, options);
process.exit(result.status ?? 1);
