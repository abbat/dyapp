smoke.checkUpdates = async () => {
  await smoke.waitForSignal('update controls', appBindings.controller.updatesShown);
  const interval = await smoke.waitForSignal(
    'weekly update interval',
    invokeTest('update_set_interval', { interval: 'week' }),
  );
  smoke.check(interval.interval === 'week', 'The update interval is committed');
  const offered = await smoke.waitForSignal(
    'update offer',
    invokeTest('ui_test_update_offer', { version: '9.9.9' }),
  );
  smoke.check(offered.availability === 'available', 'A newer compatible version is available');
  smoke.check(offered.notice, 'The offer is actionable');
  smoke.check(
    document.getElementById('update-version').textContent.includes('9.9.9'),
    'The notice names the offered version',
  );
  smoke.check(!document.getElementById('update-notice').hidden, 'The update notice is visible');
  smoke.check(
    document.getElementById('update-open').textContent.length > 0,
    'The release action is available',
  );
  const dismissed = await smoke.waitForSignal(
    'update dismissal',
    invokeTest('update_dismiss', { version: '9.9.9' }),
  );
  smoke.check(dismissed.kind === 'dismissed', 'The exact offer is dismissed');
  smoke.check(!dismissed.state.notice, 'Dismissal hides only the interruption');
  smoke.check(
    dismissed.state.availability === 'available',
    'Settings availability remains after dismissal',
  );
  smoke.check(
    document.getElementById('update-notice').hidden,
    'The notice is hidden after dismissal',
  );
};
