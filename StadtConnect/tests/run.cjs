const { spawn } = require('node:child_process');
const { appendFileSync, closeSync, openSync, readFileSync } = require('node:fs');
const path = require('node:path');
const { createRunDirectory } = require('./test-output.cjs');

const node = process.execPath;
const suites = {
  node: [
    ['syntax', node, ['--check', 'app.js']],
    ['api-syntax', node, ['--check', 'api.js']],
    ['time-syntax', node, ['--check', 'berlin-time.js']],
    ['date-input-syntax', node, ['--check', 'date-input.js']],
    ['geography', node, ['tests/geography.cjs']],
    ['place-info', node, ['tests/place-info.cjs']],
  ],
  python: [['place-info-extraction']],
  browser: [
    ['geography-browser', node, ['tests/geography-browser.cjs']],
    ['smoke', node, ['tests/smoke.cjs']],
    ['place-details', node, ['tests/place-details.cjs']],
    ['features', node, ['tests/features.cjs']],
  ],
  live: [
    ['real-browser', node, ['tests/real-browser.cjs']],
    ['live-services', node, ['tests/live-services.mjs']],
  ],
};
suites.local = [...suites.node, ...suites.python, ...suites.browser];
suites.all = [...suites.local, ...suites.live];

function runCommand(executable, args, options) {
  return new Promise(resolve => {
    const child = spawn(executable, args, options);
    let error;
    child.once('error', cause => { error = cause; });
    child.once('close', (status, signal) => resolve({ status, signal, error }));
  });
}

async function runPython(options) {
  const args = ['-B', 'tests/place-info-extraction.py'];
  const executable = process.env.STADTCONNECT_PYTHON;
  if (executable) return runCommand(executable, args, options);
  if (process.platform !== 'win32') return runCommand('python3', args, options);

  const result = await runCommand('py', ['-3', ...args], options);
  return result.error?.code === 'ENOENT' ? runCommand('python', args, options) : result;
}

async function main(group) {
  if (!Object.hasOwn(suites, group)) {
    console.error(`Unbekannte Testgruppe: ${group}`);
    process.exitCode = 1;
    return;
  }

  const runDirectory = createRunDirectory(group);
  let failures = 0;
  for (const [name, executable, args] of suites[group]) {
    console.log(`\n--- ${name} ---`);
    const logPath = path.join(runDirectory, `${name}.log`);
    const log = openSync(logPath, 'wx');
    let result;
    try {
      const options = {
        cwd: path.join(__dirname, '..'),
        env: { ...process.env, STADTCONNECT_TEST_RUN: runDirectory },
        stdio: ['ignore', log, log],
      };
      result = executable ? await runCommand(executable, args, options) : await runPython(options);
    } finally {
      closeSync(log);
    }
    const diagnostics = [result.error?.stack, result.signal && `Signal: ${result.signal}`].filter(Boolean).join('\n');
    if (diagnostics) appendFileSync(logPath, `${diagnostics}\n`);
    process.stdout.write(readFileSync(logPath));
    if (result.error || result.status !== 0) {
      failures++;
      console.error(`${name}: fehlgeschlagen (Status ${result.status ?? 'unbekannt'})`);
    }
  }
  console.log(`\nTestprogramme mit Status 0: ${suites[group].length - failures}, fehlgeschlagen: ${failures}`);
  if (failures) process.exitCode = 1;
}

main(process.argv[2] || 'local').catch(error => {
  console.error(error);
  process.exitCode = 1;
});
