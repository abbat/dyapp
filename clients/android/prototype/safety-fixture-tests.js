import { checkControls, isVisible } from './forward-reachability.js';
import { safetyFixture } from './safety-fixture.js';

const check = (condition, message) => {
  if (!condition) {
    throw new Error(message);
  }
};

const id = (name) => document.getElementById(`contact-safety-${name}`);
const click = (name) => id(name).click();

export const checkSafetyFixture = async () => {
  const fixture = safetyFixture;
  const panel = document.getElementById('profile-safety');
  check(isVisible(panel), 'Safety screen did not open');
  const initial = fixture.stage;
  check(id('status').textContent.trim(), 'Safety status is missing');
  check(fixture.verified === (initial === 'verified'), 'Wrong initial verified mark');
  const hiddenMaterial = ['loading', 'read-error', 'compare', 'device-changed'].includes(initial);
  check(
    isVisible(id('number')) === !hiddenMaterial && isVisible(id('qr')) === !hiddenMaterial,
    'Safety number or QR visibility disagrees with the current state',
  );
  check(
    !id('confirm') || initial === 'compare',
    'Final verify action is available without explicit comparison',
  );
  await checkControls([id('back'), ...id('actions').querySelectorAll('button')]);
  if (initial !== 'ready') {
    return;
  }

  click('copy');
  await Promise.resolve();
  check(fixture.stage === 'copied' && !fixture.verified, 'Copy implied verification');
  click('scan');
  fixture.complete('ready');
  check(fixture.stage === 'ready' && !fixture.verified, 'Picker cancellation implied verification');
  for (const result of ['scan-invalid', 'scan-foreign', 'scan-match']) {
    click('scan');
    fixture.complete('verified');
    check(fixture.stage === 'scanning' && !fixture.verified, 'Unexpected completion was accepted');
    fixture.complete(result);
    check(fixture.stage === result && !fixture.verified, 'Scanning implied verification');
    check(fixture.confirmations === 0, 'Scanning requested a verified mark');
  }

  click('compare');
  click('cancel');
  check(!fixture.verified && fixture.confirmations === 0, 'Cancel requested a verified mark');
  click('compare');
  const confirm = id('confirm');
  confirm.click();
  confirm.click();
  check(
    fixture.stage === 'verifying' && fixture.confirmations === 1 && !fixture.verified,
    'Verification began without a single explicit confirmation',
  );
  fixture.complete('verify-error');
  check(!fixture.verified && !id('confirm'), 'Failed verification left a mark or skipped review');
  click('compare');
  click('confirm');
  fixture.complete('verified');
  check(fixture.verified && fixture.confirmations === 2, 'Explicit success did not add a mark');
  fixture.changedDevices();
  check(!fixture.verified && fixture.stage === 'device-changed', 'New device kept the mark');
  click('acknowledge');
  check(!fixture.verified && fixture.stage === 'acknowledged', 'Acknowledgement added a mark');
  click('compare');
  click('confirm');
  fixture.complete('verified');
  click('unverify');
  check(
    !fixture.verified && fixture.stage === 'unverified',
    'Remove mark did not clear verification',
  );
};
