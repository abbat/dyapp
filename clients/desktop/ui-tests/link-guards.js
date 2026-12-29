// The link page against a stub backend; two clients linking are the smoke's.
const checkLinkScreen = smoke.uiSmokeLifecycleGuards.linkScreen;
// Every chat of a linked device says where its history starts; no chat of a first device does.
const checkLinkedNotice = async () => {
  const notice = document.getElementById('chat-linked-notice');
  const peer = 'cd'.repeat(32);
  const call = (linked) => (command) => {
    if (command === 'chat_history') {
      return Promise.resolve({ state: 'open', messages: [] });
    }
    if (command === 'linked_device') {
      return Promise.resolve(linked);
    }
    return Promise.resolve(false);
  };
  await openArea('chats-area');
  await appBindings.openChat(peer, call(true));
  if (notice.hidden) {
    throw new Error('a chat on a linked device has no history notice');
  }
  await smoke.shot('chat-linked');
  await appBindings.openChat(peer, call(false));
  if (!notice.hidden) {
    throw new Error('a chat on a first device says it is linked');
  }
  appBindings.closeChat();
};
// Linking two real clients: each half is a step of its own process, the node carries the record.
const linkUntil = async (check, what, ms = 60_000) => {
  const end = Date.now() + ms;
  for (;;) {
    const value = await check();
    if (value) {
      return value;
    }
    if (Date.now() > end) {
      throw new Error(`no ${what}`);
    }
    await new Promise((resolve) => {
      setTimeout(resolve, 500);
    });
  }
};
const liveDevices = (count) =>
  linkUntil(
    async () => (await invokeTest('list_devices', { live: true })).length === count,
    `${count} devices`,
  );
const linkWaitStep = async (mode, seed) => {
  document.getElementById(`${mode}-choice`).click();
  document.getElementById('link-identity').click();
  await waitFor('wizard-network');
  const rows = await submitCheck(seed);
  if (rows.join() !== 'connected') {
    throw new Error(`link network rows ${rows}`);
  }
  const code = await linkUntil(() => document.getElementById('link-code').textContent, 'link code');
  await invokeTest('ui_test_link_code', { code });
  await linkUntil(() => shown('link-done'), 'linked identity', 120_000);
  if (
    shown('link-pending') ||
    !document
      .getElementById('link-peer')
      .textContent.includes(appApi.peerName(appBindings.linkJoined.peerId))
  ) {
    throw new Error('the link did not finish');
  }
  await smoke.shot('link-joined');
  document.getElementById('link-open').click();
  await waitFor('identity');
  await liveDevices(2);
  return appBindings.linkJoined.peerId;
};
const linkSendStep = async (code) => {
  await openArea('settings', 'devices');
  await appApi.devicesShown;
  document.getElementById('device-link').click();
  document.getElementById('device-code').value = code;
  document.getElementById('device-code-next').click();
  await appApi.codeChecked;
  document.getElementById('device-confirm-action').click();
  await appApi.linkSent;
  if (document.getElementById('devices-status').textContent !== appApi.strings['devices.sent']) {
    throw new Error('the link was not sent');
  }
};
const linkDisconnectStep = async () => {
  await openArea('settings', 'devices');
  await liveDevices(2);
  await appBindings.showDevices();
  document.getElementById('device-disconnect-1').click();
  document.getElementById('disconnect-action').click();
  const dialog = document.getElementById('disconnect');
  await appApi.disconnectDone;
  if (dialog.open) {
    throw new Error(
      `disconnect failed: ${document.getElementById('disconnect-problem').textContent}`,
    );
  }
  await closed(dialog);
  await appApi.devicesShown;
  if (document.getElementById('devices-status').textContent !== appApi.strings['devices.gone']) {
    throw new Error('the device was not disconnected');
  }
  await liveDevices(1);
};
// The catch-up of the launch may already have wiped it, so a failed pass here means nothing.
const linkWipedStep = async () => {
  const { identityState } = await import(new URL('identity-state.js', document.baseURI).href);
  const { controller: removal } = await import(new URL('remove.js', document.baseURI).href);
  const deviceRevoked = removal.deviceRevoked;
  const receipts = [];
  removal.deviceRevoked = async (slot) => {
    receipts.push(`enter slot=${slot} current=${identityState.current?.slot || 'none'}`);
    try {
      await deviceRevoked(slot);
    } finally {
      receipts.push(
        `exit current=${identityState.current?.slot || 'none'} hidden=${appBindings.revokedDialog.hidden} open=${appBindings.revokedDialog.open}`,
      );
    }
  };
  try {
    await linkUntil(async () => {
      await invokeTest('receive_mail').catch(() => {
        // Check the revoked state even when no mail arrives.
      });
      return shown('revoked');
    }, 'wipe');
  } catch (error) {
    throw new Error(
      `${error}; ${receipts.join('; ') || 'no JS event'}; current=${identityState.current?.slot || 'none'} hidden=${appBindings.revokedDialog.hidden} open=${appBindings.revokedDialog.open}`,
    );
  }
  const dismissed = closed(appBindings.revokedDialog);
  document.getElementById('revoked-ok').click();
  await dismissed;
  await waitFor('setup');
  if (document.activeElement !== document.querySelector('#setup h1')) {
    throw new Error('Revocation notice did not focus the next screen heading');
  }
};
// Returns the peer id the smoke compares, empty for a client that lost its identity.
const linkStep = async (step, mode, state) => {
  const value = step.slice(step.indexOf(':') + 1);
  if (step.startsWith('link-wait:')) {
    return linkWaitStep(mode, value);
  }
  if (step === 'link-wiped') {
    await linkWipedStep();
    return '';
  }
  await (step === 'link-disconnect' ? linkDisconnectStep() : linkSendStep(value));
  return state.peerId;
};
smoke.uiSmokeGuards = Object.freeze({
  ...smoke.uiSmokeGuards,
  checkLinkScreen,
  linkStep,
  checkLinkedNotice,
});
