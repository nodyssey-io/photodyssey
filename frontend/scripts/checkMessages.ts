// Fails when the message files have different keys, when a key is unused,
// or when the code uses a key that does not exist.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import ts from 'typescript';

const root = join(import.meta.dirname, '..');
const sourceDirectory = join(root, 'source');
const messagesDirectory = join(sourceDirectory, 'localization', 'messages');
const languages = ['fr', 'en'];
const descriptorFunctions = new Set(['formatMessage', 'defineMessage', 'defineMessages']);

const problems: string[] = [];
const usedKeys = new Map<string, string>();

function recordIdentifier(value: ts.Node | undefined, location: string): void {
  if (value && ts.isStringLiteralLike(value)) usedKeys.set(value.text, location);
  else problems.push(`${location}: a message id must be a string literal`);
}

function collectDescriptors(node: ts.Node, location: string): void {
  if (!ts.isObjectLiteralExpression(node)) return;
  for (const property of node.properties) {
    if (!ts.isPropertyAssignment(property)) continue;
    if (property.name.getText() === 'id') recordIdentifier(property.initializer, location);
    else collectDescriptors(property.initializer, location);
  }
}

function visit(node: ts.Node, file: ts.SourceFile): void {
  const location = `${relative(root, file.fileName)}:${String(
    file.getLineAndCharacterOfPosition(node.getStart()).line + 1,
  )}`;
  if (ts.isCallExpression(node)) {
    const callee = node.expression;
    const name = ts.isPropertyAccessExpression(callee) ? callee.name.text : callee.getText();
    const [descriptor] = node.arguments;
    if (descriptorFunctions.has(name) && descriptor) collectDescriptors(descriptor, location);
  }
  if (ts.isJsxOpeningLikeElement(node) && node.tagName.getText() === 'FormattedMessage') {
    for (const attribute of node.attributes.properties) {
      if (ts.isJsxAttribute(attribute) && attribute.name.getText() === 'id') {
        recordIdentifier(attribute.initializer, location);
      }
    }
  }
  ts.forEachChild(node, (child) => {
    visit(child, file);
  });
}

for (const entry of readdirSync(sourceDirectory, { recursive: true, encoding: 'utf8' })) {
  if (!/\.tsx?$/.test(entry) || /\.test\.tsx?$/.test(entry) || entry.startsWith('generated')) {
    continue;
  }
  const path = join(sourceDirectory, entry);
  const file = ts.createSourceFile(path, readFileSync(path, 'utf8'), ts.ScriptTarget.Latest, true);
  visit(file, file);
}

const keysByLanguage = new Map(
  languages.map((language) => {
    const content = readFileSync(join(messagesDirectory, `${language}.json`), 'utf8');
    return [language, new Set(Object.keys(JSON.parse(content) as Record<string, string>))];
  }),
);
const allKeys = new Set([...keysByLanguage.values()].flatMap((keys) => [...keys]));

for (const [language, keys] of keysByLanguage) {
  for (const key of allKeys) {
    if (!keys.has(key)) problems.push(`${language}.json: missing key "${key}"`);
  }
}
for (const key of allKeys) {
  if (!usedKeys.has(key)) problems.push(`unused key "${key}"`);
}
for (const [key, location] of usedKeys) {
  if (!allKeys.has(key)) problems.push(`${location}: unknown key "${key}"`);
}

if (problems.length > 0) {
  console.error(problems.join('\n'));
  process.exitCode = 1;
} else {
  console.log(`${String(allKeys.size)} message keys, all used, in ${languages.join(' and ')}.`);
}
