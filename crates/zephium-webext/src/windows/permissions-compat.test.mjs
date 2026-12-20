import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('./permissions-compat.js', import.meta.url), 'utf8');

function fixture(request) {
  const chrome = {permissions: {request}, runtime: {}};
  const context = vm.createContext({
    chrome,
    location: {protocol: 'chrome-extension:'},
  });
  vm.runInContext(source, context);
  return chrome;
}

test('an undeclared optional permission is refused as false, not a modal', async () => {
  const chrome = fixture(async () => {
    throw new Error(
      "Only permissions specified in the manifest may be requested. 'privacy' was not.",
    );
  });
  assert.equal(await chrome.permissions.request({permissions: ['privacy']}), false);
  const callback = await new Promise(resolve =>
    chrome.permissions.request({permissions: ['privacy']}, resolve),
  );
  assert.equal(callback, false);
  assert.equal(chrome.runtime.lastError, undefined);
});

test('a granted permission and unrelated failures keep native settlement', async () => {
  const granted = fixture(async () => true);
  assert.equal(await granted.permissions.request({permissions: ['privacy']}), true);

  const broken = fixture(async () => {
    throw new Error('This function must be called during a user gesture');
  });
  await assert.rejects(
    broken.permissions.request({permissions: ['privacy']}),
    /user gesture/,
  );
  const callbackError = await new Promise(resolve =>
    broken.permissions.request({permissions: ['privacy']}, () =>
      resolve(broken.runtime.lastError?.message),
    ),
  );
  assert.match(callbackError, /user gesture/);
  assert.equal(broken.runtime.lastError, undefined);
});

test('ordinary web pages are left alone', () => {
  const request = async () => true;
  const chrome = {permissions: {request}, runtime: {}};
  const context = vm.createContext({chrome, location: {protocol: 'https:'}});
  vm.runInContext(source, context);
  assert.equal(chrome.permissions.request, request);
});
