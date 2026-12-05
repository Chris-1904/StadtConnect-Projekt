const fs = require('node:fs');
const path = require('node:path');

function createRunDirectory(suite) {
  const parent = process.env.STADTCONNECT_TEST_RUN || path.join(__dirname, 'artifacts');
  fs.mkdirSync(parent, { recursive: true });
  const directory = fs.mkdtempSync(path.join(parent, `${suite}-`));
  console.log(`Testausgaben: ${directory}`);
  return directory;
}

module.exports = { createRunDirectory };
