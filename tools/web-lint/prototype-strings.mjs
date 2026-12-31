import fs from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(`${process.env.DYAPP_WEB_TOOLS ?? '/opt/web-lint'}/package.json`);
const { parse } = require('acorn');

const filename = process.argv[2];
if (!filename) {
  throw new Error('Usage: prototype-strings.mjs <strings.js>');
}
const tree = parse(fs.readFileSync(filename, 'utf8'), {
  ecmaVersion: 'latest',
  sourceType: 'script',
});
const catalogue = tree.body
  .filter((node) => node.type === 'VariableDeclaration')
  .flatMap((node) => node.declarations)
  .find((node) => node.id.type === 'Identifier' && node.id.name === 'STRINGS')?.init;
if (catalogue?.type !== 'ObjectExpression') {
  throw new Error(`Missing STRINGS catalogue: ${filename}`);
}

const property = (object, name) =>
  object?.properties.find(
    (entry) =>
      entry.type === 'Property' && !entry.computed && (entry.key.name ?? entry.key.value) === name,
  )?.value;
const text = (node) => {
  if (node?.type === 'Literal' && typeof node.value === 'string') {
    return node.value;
  }
  if (node?.type === 'TemplateLiteral' && node.expressions.length === 0) {
    return node.quasis[0].value.cooked;
  }
};
const result = {};
for (const language of ['en', 'ru']) {
  const entries = property(catalogue, language);
  if (entries?.type !== 'ObjectExpression') {
    throw new Error(`Missing ${language} prototype catalogue`);
  }
  result[language] = {};
  for (const entry of entries.properties) {
    if (entry.type !== 'Property' || entry.computed) {
      continue;
    }
    const key = entry.key.name ?? entry.key.value;
    const value = text(entry.value);
    if (typeof key === 'string' && value !== undefined) {
      result[language][key] = value;
    }
  }
}
process.stdout.write(`${JSON.stringify(result)}\n`);
