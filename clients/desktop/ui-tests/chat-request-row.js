// Request row hierarchy and whole-unit status placement at native text scales.
(() => {
  const check = (ok, reason) => {
    if (!ok) {
      throw new Error(reason);
    }
  };
  const assertRequestRow = (expectedName) => {
    const row = document.querySelector('#chats-requests .list-button');
    const primary = row.querySelector('.chat-primary');
    const name = primary.querySelector('b');
    const status = primary.querySelector('.status-lozenge');
    const secondary = row.querySelector('.chat-secondary');
    const preview = row.querySelector('.chat-preview');
    const marker = name.querySelector('.verification-mark');
    check(
      name.textContent.includes(expectedName) &&
        !name.textContent.includes(appApi.strings['peer.unverified']) &&
        marker?.getAttribute('aria-label') === appApi.strings['peer.unverified'] &&
        marker.querySelector('use').getAttribute('href') === '#i-shield-question' &&
        marker.title.includes(appApi.strings['view.safety.compare']),
      'Request primary compact verification marker changed',
    );
    check(
      !status.classList.contains('badge') &&
        status.textContent === appApi.strings['chats.state.requestReceived'],
      'Request status is not a lozenge',
    );
    check(
      secondary === null &&
        name.textContent.includes(
          appBindings.shortPeerId(row.getAttribute('data-peer-id') || ''),
        ) &&
        getComputedStyle(preview).display === 'block',
      'Request secondary metadata or preview hierarchy changed',
    );
    const primaryBounds = primary.getBoundingClientRect();
    const nameBounds = name.getBoundingClientRect();
    const statusBounds = status.getBoundingClientRect();
    const sameLine =
      statusBounds.top < nameBounds.bottom - 1 && statusBounds.bottom > nameBounds.top + 1;
    check(
      statusBounds.left >= primaryBounds.left - 1 &&
        statusBounds.right <= primaryBounds.right + 1 &&
        (sameLine
          ? statusBounds.left >= nameBounds.right - 1
          : Math.abs(statusBounds.left - primaryBounds.left) <= 1 &&
            statusBounds.top >= nameBounds.bottom - 1) &&
        document.documentElement.scrollWidth <= innerWidth + 1,
      'Request status split across arbitrary positions or overflowed',
    );
  };
  const showRequestRow = async (request, state, name) => {
    await appApi.showChats((command) => {
      if (command === 'receive_mail') {
        return Promise.resolve(0);
      }
      if (command === 'chat_rows') {
        return Promise.resolve([{ ...request, state, unreadCount: 12 }]);
      }
      if (command === 'liked_you') {
        return Promise.resolve([]);
      }
      if (command === 'contact_names') {
        return Promise.resolve([{ peerId: request.peerId, name, verified: false }]);
      }
      throw new Error(`unexpected request row command: ${command}`);
    });
  };
  const checkLegacyLayoutRejected = async (request, name) => {
    await showRequestRow(request, 'requestReceived', name);
    const primary = document.querySelector('#chats-requests .chat-primary');
    const legacyName = document.createElement('b');
    legacyName.textContent = `${name} · ${appApi.strings['peer.unverified']}`;
    const status = primary.querySelector('.status-lozenge');
    status.className = 'badge';
    primary.replaceChildren(legacyName, status);
    let rejected = false;
    try {
      assertRequestRow(name);
    } catch {
      rejected = true;
    }
    check(rejected, 'Single inline b + badge passed its negative control');
  };
  smoke.checkChatRequestRow = async (request) => {
    const [original] = await invokeTest('ui_test_window', { set: null });
    try {
      for (const width of [1280, 440]) {
        for (const scale of ['100', '200']) {
          await smoke.resizeWindow({
            ...original,
            width: Math.round(width * devicePixelRatio),
            height: original.height,
          });
          await smoke.withCaptureAppearance('light', scale, async () => {
            for (const name of ['Anna', 'x'.repeat(64)]) {
              await showRequestRow(request, 'requestReceived', name);
              assertRequestRow(name);
              await smoke.shot(`chat-request-row-${width}-${scale}`);
            }
            await showRequestRow(request, 'open', 'Anna');
            if (document.querySelector('#chats-requests .status-lozenge')) {
              throw new Error('Open row retained request status');
            }
          });
        }
      }
    } finally {
      await smoke.resizeWindow(original);
    }
    await checkLegacyLayoutRejected(request, 'Anna');
  };
})();
