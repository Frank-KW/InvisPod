// Read-only review probes. These assert observed defects, not desired behavior.
// Run from the repository root: node docs/review-evidence/frontend-probes.cjs
// Uses the current component's declarations; omits Svelte rendering/reactivity.
// Tauri IPC, clipboard, lifecycle hooks, timers, and strength scoring are stubs.
const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const { webcrypto } = require('node:crypto');
const ts = require('typescript');

const raw = fs.readFileSync('src/App.svelte', 'utf8').split('<script lang="ts">')[1].split('</script>')[0];
const parsed = ts.createSourceFile('component.ts', raw, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
const declarations = parsed.statements.filter(s => !ts.isImportDeclaration(s) && !ts.isLabeledStatement(s)
  && !(ts.isExpressionStatement(s) && ts.isCallExpression(s.expression)
    && ['onMount', 'onDestroy'].includes(s.expression.expression.getText(parsed))))
  .map(s => s.getFullText(parsed)).join('\n');
const compiled = ts.transpileModule(declarations, { compilerOptions: { target: ts.ScriptTarget.ES2021 } }).outputText;

async function probe(name, body, handler = async () => undefined) {
  const timers = new Map();
  const calls = [];
  const errors = [];
  let clipboard = '';
  let timerID = 0;
  const context = {
    assert, crypto: webcrypto, Date, Blob, URL,
    console: { error: (...x) => errors.push(x) },
    invoke: async (command, args) => { calls.push({ command, args }); return handler(command, args); },
    zxcvbn: () => ({ score: 3 }), zxcvbnOptions: { setOptions() {} }, zxcvbnCommonPackage: {},
    setTimeout: (fn, ms) => { timers.set(++timerID, { fn, ms }); return timerID; },
    clearTimeout: id => timers.delete(id),
    navigator: { clipboard: { writeText: async value => { clipboard = value; } } },
    calls, errors, timers, getClipboard: () => clipboard,
    document: { createElement: () => ({ click() {} }) },
  };
  context.window = { setTimeout: context.setTimeout, addEventListener() {}, removeEventListener() {} };
  await vm.runInNewContext(`${compiled}\n(async () => { ${body} })()`, context);
  console.log(`CONFIRMED: ${name}`);
}

(async () => {
  await probe('credential whitespace is silently removed', `
    entryName = 'Synthetic account'; entryUsername = 'fixture'; entryPassword = '  synthetic credential  ';
    savePassword(); assert.equal(items[0].password, 'synthetic credential');
  `);
  await probe('failed pending save is followed by lock and loss of in-memory edits', `
    vaultStatus = 'unlocked'; lastSavedPayload = 'older fixture'; scheduleVaultSave();
    await lockNow(); assert.equal(items.length, 0); assert.equal(vaultStatus, 'locked');
    assert.equal(lockError, ''); assert.equal(errors.length, 1);
    assert.equal(calls.map(x => x.command).join(','), 'save_vault,lock_vault');
  `, async command => { if (command === 'save_vault') throw new Error('synthetic disk failure'); });
  await probe('password change marks pending or previously failed-save edits clean', `
    vaultStatus = 'unlocked'; lastSavedPayload = 'older fixture'; scheduleVaultSave();
    currentMasterPassword = 'fixture-current'; newMasterPassword = confirmNewMasterPassword = 'fixture-new-password';
    await handleChangePasswordSubmit(); const save = [...timers.values()].find(x => x.ms === 250); save.fn();
    await Promise.resolve(); assert.equal(lastSavedPayload, serializeVaultPayload());
    assert.equal(calls.filter(x => x.command === 'save_vault').length, 0);
    lastSavedPayload = 'older fixture after failed write'; scheduleVaultSave(); await flushPendingSave();
    assert.equal(lastSavedPayload, 'older fixture after failed write'); assert.equal(errors.length, 1);
    currentMasterPassword = 'fixture-current'; newMasterPassword = confirmNewMasterPassword = 'fixture-new-password';
    await handleChangePasswordSubmit(); scheduleVaultSave();
    assert.equal(lastSavedPayload, serializeVaultPayload()); assert.equal(saveTimer, null);
    assert.equal(calls.filter(x => x.command === 'save_vault').length, 1);
  `, async command => { if (command === 'save_vault') throw new Error('synthetic transient write failure'); });
  await probe('malformed/future payload falls back to demo data without rejecting it', `
    applyVaultPayload('{invalid'); assert.equal(items[0].id, 'demo-email');
    applyVaultPayload(JSON.stringify({ version: 999 })); assert.equal(items[0].id, 'demo-email');
    applyVaultPayload(JSON.stringify({ items: [{ id: 'fixture', name: 'Fixture', password: 'fixture' }] }));
    assert.equal(items.length, 1); assert.equal(items[0].username, undefined);
  `);
  await probe('lock leaves the generated password and clipboard contents in place', `
    vaultStatus = 'unlocked'; generatedPassword = 'synthetic-generated-secret';
    await copyText(generatedPassword, 'generator'); await lockNow();
    assert.equal(generatedPassword, 'synthetic-generated-secret');
    assert.equal(getClipboard(), 'synthetic-generated-secret');
  `);
  await probe('encrypted backup request omits settings', `
    vaultStatus = 'unlocked'; settings.autoLockMinutes = 17; await exportBackup();
    const payload = JSON.parse(calls.find(x => x.command === 'export_backup').args.payload);
    assert.equal(payload.settings, undefined); assert.ok(Array.isArray(payload.items));
  `, async command => command === 'export_backup' ? 'synthetic encrypted container' : undefined);
})().catch(error => { console.error(error); process.exitCode = 1; });
