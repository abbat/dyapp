// Scoped fixture/assertion helpers and shared smoke scenarios.
{
  // Desktop UI smoke: Chats list, first text, send, Clear and the two-client scenario.
  // Evaluated after identity.js in the same page scope.
  // The local projection renders requests, unread counts and original timestamps without a node.
  const peerMessage = '<mark>hello</mark> & text';
  const assertChatProjectionLocalChatsRowsDisappearedWhenTheNode = (request, conversation) => {
    if (
      !request ||
      !conversation ||
      !request.textContent.includes(peerMessage) ||
      request.querySelector('mark') ||
      !request.textContent.includes(appApi.strings['chats.state.requestReceived']) ||
      !request.querySelector('.meta .caption').textContent ||
      !request.textContent.includes('2') ||
      !conversation.textContent.includes(appApi.strings['chats.deleted']) ||
      document.getElementById('chats-status').textContent !== appApi.strings['chats.notConnected']
    ) {
      throw new Error('local Chats rows disappeared when the node failed');
    }
  };
  const assertChatProjectionChatHistoryDidNotClearLocalUnread = (marked) => {
    if (
      !marked ||
      appBindings.chatDetail.hidden ||
      !appBindings.chatMessages.textContent.includes(peerMessage) ||
      appBindings.chatMessages.querySelector('mark') ||
      document.querySelector('#chats-requests .meta .badge')
    ) {
      throw new Error('chat history did not clear local unread');
    }
  };
  const assertChatProjectionReplyDidNotOpenConversationOrRemove = (sentArgs, peer) => {
    if (
      sentArgs.peerId !== peer ||
      sentArgs.text !== 'reply' ||
      appBindings.chatInput.value ||
      appBindings.activeChat.state !== 'open' ||
      document.querySelector('#chats-requests button') ||
      document
        .querySelector(`#chat-list button[data-peer-id="${peer}"]`)
        ?.textContent.includes(appApi.strings['chats.state.requestReceived'])
    ) {
      throw new Error('reply did not open conversation or remove request marker');
    }
  };
  const assertChatProjectionSecondUnansweredFirstMessageIsEnabled = () => {
    if (
      !appBindings.chatInput.disabled ||
      !appBindings.chatSend.disabled ||
      document.getElementById('chat-first-notice').hidden
    ) {
      throw new Error('second unanswered first message is enabled');
    }
  };
  const assertChatProjectionAClosedChatCanStillBeWritten = () => {
    if (
      !appBindings.chatInput.disabled ||
      !appBindings.chatSend.disabled ||
      document.getElementById('chat-closed-notice').hidden ||
      [...appBindings.chatMessages.querySelectorAll('button')].some(
        (button) => button.textContent === appApi.strings['chats.edit'],
      )
    ) {
      throw new Error('a closed chat can still be written to');
    }
  };
  const assertChatProjectionSendFailure = (expected) => {
    if (
      appBindings.chatInput.value !== 'keep draft' ||
      appBindings.chatComposeStatus.textContent !== appApi.strings[expected] ||
      appBindings.chatComposeStatus.getAttribute('role') !== 'alert' ||
      !appBindings.chatComposeStatus.classList.contains('error') ||
      appBindings.chatComposeRecovery.hidden === (expected === 'chats.ownUnpublished')
    ) {
      throw new Error(`refused send lost its draft or ${expected} error presentation`);
    }
  };
  const checkChatProjectionStale = async (peer, message, rows) => {
    const readyState = appBindings.current;
    const finishHistoryCall = smoke.pendingSmokeCall();
    const oldHistory = appBindings.openChat(peer, () => finishHistoryCall.call());
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    finishHistoryCall.resolve({ state: 'open', messages: [message] });
    await oldHistory;
    if (!appBindings.chatDetail.hidden)
      throw new Error('old chat history opened after identity switch');
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [message] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected stale-send setup: ${command}`);
    });
    appBindings.chatInput.value = 'late';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    await appApi.composerShown;
    const finishSendCall = smoke.pendingSmokeCall();
    const oldSend = appBindings.sendChatText(() => finishSendCall.call());
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    finishSendCall.resolve({ id: [1], queued: null });
    await oldSend;
    if (!appBindings.chatDetail.hidden || appBindings.chatInput.value)
      throw new Error('old send painted new identity');
  };
  const recoveryPreview = () => Promise.resolve();
  const rejectOwnUnpublished = () =>
    appBindings.sendChatText((command) => {
      if (command === 'send_chat_text') return Promise.reject('ownUnpublished');
      throw new Error(`unexpected publication recovery command: ${command}`);
    });
  const reopenRecoveredDraft = async (peer, message, rows) => {
    appBindings.showArea('chats-area');
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [message] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected recovery reopen command: ${command}`);
    });
    appBindings.chatInput.value = 'keep draft';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    await appApi.composerShown;
  };
  const checkPublicationRecovery = async () => {
    await rejectOwnUnpublished();
    assertChatProjectionSendFailure('chats.ownUnpublished');
    await appBindings.beginPublicationRecovery(recoveryPreview);
    if (byId('profile-area').hidden) throw new Error('publication recovery did not open Profile');
    document.dispatchEvent(new CustomEvent('dyapp:profile-published'));
    await appBindings.chatPublicationRecovery;
    await appApi.composerShown;
    if (
      byId('chats-area').hidden ||
      appBindings.chatInput.value !== 'keep draft' ||
      appBindings.chatInput.disabled ||
      document.activeElement !== appBindings.chatInput ||
      !appBindings.chatComposeRecovery.hidden
    ) {
      throw new Error('publication recovery did not restore exactly the original draft');
    }
  };
  const checkStalePublicationRecovery = async (peer, message, rows) => {
    await rejectOwnUnpublished();
    await appBindings.beginPublicationRecovery(recoveryPreview);
    appBindings.chatInput.value = 'newer draft';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    document.dispatchEvent(new CustomEvent('dyapp:profile-published'));
    await appBindings.chatPublicationRecovery;
    if (byId('profile-area').hidden || appBindings.chatInput.value !== 'newer draft')
      throw new Error('stale recovery replaced the newer draft');
    await reopenRecoveredDraft(peer, message, rows);
    await rejectOwnUnpublished();
    await appBindings.beginPublicationRecovery(recoveryPreview);
    const readyState = appBindings.current;
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    document.dispatchEvent(new CustomEvent('dyapp:profile-published'));
    if (appBindings.chatPublicationRecovery !== undefined)
      throw new Error('identity change retained publication recovery');
    await appBindings.act(Promise.resolve(readyState));
    await reopenRecoveredDraft(peer, message, rows);
  };
  const checkChatProjectionSendFailures = async (peer, message, reply, rows) => {
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [message] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected open command: ${command}`);
    });
    appBindings.chatInput.value = 'keep draft';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    await appApi.composerShown;
    const failures = [
      ['notConnected', 'chats.notConnected'],
      ['peerUnavailable', 'chats.peerUnavailable'],
      ['ownUnpublished', 'chats.ownUnpublished'],
      ['unpublished', 'chats.unpublished'],
      ['deviceUnlisted', 'chats.deviceUnlisted'],
      ['checkClock', 'chats.checkClock'],
      ['storage /private/path', 'chats.sendFailed'],
    ];
    for (const [code, expected] of failures) {
      await appBindings.sendChatText((command) => {
        if (command === 'send_chat_text') return Promise.reject(code);
        // An unrelated own write must not make this refused draft look committed.
        if (command === 'chat_history')
          return Promise.resolve({ state: 'open', messages: [message, reply] });
        throw new Error(`unexpected failed send command: ${command}`);
      });
      assertChatProjectionSendFailure(expected);
      await appApi.composerShown;
    }
    await checkPublicationRecovery();
    await checkStalePublicationRecovery(peer, message, rows);
    await appBindings.sendChatText((command) => {
      if (command === 'send_chat_text')
        return Promise.resolve({ id: reply.id, queued: 'nodeFailed' });
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [message, reply] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected staged send command: ${command}`);
    });
    if (
      appBindings.chatInput.value ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.queued'] ||
      appBindings.chatComposeStatus.getAttribute('role') !== 'status' ||
      appBindings.chatComposeStatus.classList.contains('error')
    ) {
      throw new Error('staged failed send could be duplicated');
    }
    document.getElementById('chat-back').click();
    if (!appBindings.chatDetail.hidden || appBindings.chatOverview.hidden)
      throw new Error('chat Back did not show the list');
    await checkChatProjectionStale(peer, message, rows);
  };
  const tokenColor = (name) => {
    const probe = document.createElement('span');
    probe.style.color = `var(${name})`;
    document.body.append(probe);
    const color = getComputedStyle(probe).color;
    probe.remove();
    return color;
  };
  const checkComposerSurface = (disabled, failed = false) => {
    const input = getComputedStyle(appBindings.chatInput);
    if (
      appBindings.chatInput.disabled !== disabled ||
      input.backgroundColor !== tokenColor('--surface') ||
      input.color !== tokenColor('--text') ||
      input.borderColor !== tokenColor('--line') ||
      input.opacity !== '1'
    ) {
      throw new Error(`composer surface disagrees with its tokens or disabled=${disabled}`);
    }
    const thread = getComputedStyle(appBindings.chatMessages);
    if (!/^(transparent|rgba\(0, 0, 0, 0\))$/.test(thread.backgroundColor))
      throw new Error('thread no longer exposes the approved body background');
    if (getComputedStyle(document.body).backgroundColor !== tokenColor('--bg'))
      throw new Error('thread parent lost the approved body background token');
    const status = appBindings.chatComposeStatus;
    if (
      status.getAttribute('role') !== (failed ? 'alert' : 'status') ||
      status.classList.contains('error') !== failed ||
      (failed && getComputedStyle(status).color !== tokenColor('--danger')) ||
      (failed && status.scrollWidth > status.clientWidth + 1)
    ) {
      throw new Error(`composer returned the wrong error semantics after failed=${failed}`);
    }
  };
  const openSurfaceChat = async (peer, state, message, rows) => {
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history') return Promise.resolve({ state, messages: [message] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected surface command: ${command}`);
    });
  };
  const checkSendingSurface = async (message, reply, rows) => {
    const pending = smoke.pendingSmokeCall();
    const sending = appBindings.sendChatText((command) => {
      if (command === 'send_chat_text') return pending.call();
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [message, reply] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected sending command: ${command}`);
    });
    await pending.started;
    checkComposerSurface(true);
    pending.resolve({ id: reply.id, queued: null });
    await sending;
  };
  const checkSurfaceStates = async (peer, message, reply, rows, theme, scale) => {
    await openSurfaceChat(peer, 'open', message, rows);
    checkComposerSurface(false);
    await appBindings.sendChatText((command) => {
      if (command === 'send_chat_text') return Promise.reject('ownUnpublished');
      throw new Error(`unexpected failed surface command: ${command}`);
    });
    checkComposerSurface(false, true);
    await smoke.shot(`chat-send-failed-${theme}-${scale}`);
    await checkSendingSurface(message, reply, rows);
    await openSurfaceChat(peer, 'requestSent', reply, rows);
    checkComposerSurface(true);
    if (byId('chat-first-notice').hidden)
      throw new Error('requestSent lost its non-color state cue');
    await openSurfaceChat(peer, 'closed', reply, rows);
    checkComposerSurface(true);
    if (byId('chat-closed-notice').hidden)
      throw new Error('closed chat lost its non-color state cue');
  };
  const checkComposerSurfaceMatrix = async (peer, message, reply, rows) => {
    for (const theme of ['light', 'dark']) {
      for (const scale of ['100', '200']) {
        await smoke.withCaptureAppearance(theme, scale, () =>
          checkSurfaceStates(peer, message, reply, rows, theme, scale),
        );
      }
    }
  };
  const openLayoutHistory = async (peer, state, message, count, rows) => {
    const messages = Array.from({ length: count }, (_, index) => ({
      ...message,
      id: [index + 1],
      author: index % 2 ? peer : appBindings.current.peerId,
      sentAtMs: index * 1000,
    }));
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history') return Promise.resolve({ state, messages });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected layout command: ${command}`);
    });
  };
  const checkConversationLayout = (allowScroll) => {
    const detail = byId('chat-detail');
    const thread = byId('chat-messages');
    const form = byId('chat-composer');
    const detailStyle = getComputedStyle(detail);
    if (detailStyle.display !== 'flex' || detailStyle.flexDirection !== 'column')
      throw new Error('chat detail is not a column flex container');
    if (getComputedStyle(thread).flexGrow !== '1')
      throw new Error('chat thread does not consume the remaining space');
    if (allowScroll) form.scrollIntoView({ block: 'end' });
    const detailBounds = detail.getBoundingClientRect();
    const formBounds = form.getBoundingClientRect();
    if (
      Math.abs(detailBounds.bottom - formBounds.bottom) > 0.5 ||
      formBounds.top < byId('chat-state').getBoundingClientRect().bottom - 0.5 ||
      formBounds.bottom > window.innerHeight + 0.5
    ) {
      throw new Error('composer is detached from the conversation bottom');
    }
    if (document.documentElement.scrollWidth > window.innerWidth + 1)
      throw new Error('conversation introduced horizontal page overflow');
    const last = thread.lastElementChild?.getBoundingClientRect();
    const threadBounds = thread.getBoundingClientRect();
    if (last && (last.top < threadBounds.top - 0.5 || last.bottom > threadBounds.bottom + 0.5))
      throw new Error('latest message is not visible inside the thread');
  };
  const checkLayoutNegativeControl = async (peer, message, rows) => {
    await openLayoutHistory(peer, 'none', message, 0, rows);
    const detail = byId('chat-detail');
    const thread = byId('chat-messages');
    detail.style.display = 'block';
    detail.style.flexDirection = '';
    thread.style.flex = '';
    let rejected = false;
    try {
      checkConversationLayout(false);
    } catch {
      rejected = true;
    } finally {
      detail.style.display = '';
      detail.style.flexDirection = '';
      thread.style.flex = '';
    }
    if (!rejected) throw new Error('non-flex conversation layout passed its negative control');
  };
  const checkLayoutStates = async (peer, message, reply, rows, theme, scale) => {
    await openLayoutHistory(peer, 'none', message, 0, rows);
    checkConversationLayout(true);
    if (theme === 'light' && scale === '100') await smoke.shot('chat-layout-empty');
    await appBindings.sendChatText((command) => {
      if (command === 'send_chat_text') return Promise.reject('notConnected');
      throw new Error(`unexpected failed layout command: ${command}`);
    });
    checkConversationLayout(true);
    await openLayoutHistory(peer, 'open', message, 1, rows);
    checkConversationLayout(true);
    await openLayoutHistory(peer, 'open', reply, 60, rows);
    byId('chat-messages').scrollTop = byId('chat-messages').scrollHeight;
    checkConversationLayout(true);
    if (theme === 'light' && scale === '100') await smoke.shot('chat-layout-long');
    await openLayoutHistory(peer, 'requestSent', reply, 1, rows);
    checkConversationLayout(true);
    if (byId('chat-first-notice').hidden) throw new Error('requestSent lost its explanation');
    await openLayoutHistory(peer, 'closed', reply, 1, rows);
    checkConversationLayout(true);
    if (byId('chat-closed-notice').hidden) throw new Error('closed chat lost its explanation');
  };
  const checkConversationLayoutMatrix = async (peer, message, reply, rows) => {
    const [original] = await invokeTest('ui_test_window', { set: null });
    try {
      for (const [width, height] of [
        [1280, 800],
        [440, 800],
        [440, 600],
      ]) {
        await smoke.resizeWindow({
          ...original,
          width: Math.round(width * devicePixelRatio),
          height: Math.round(height * devicePixelRatio),
        });
        for (const theme of ['light', 'dark']) {
          for (const scale of ['100', '200']) {
            await smoke.withCaptureAppearance(theme, scale, () =>
              checkLayoutStates(peer, message, reply, rows, theme, scale),
            );
          }
        }
      }
    } finally {
      await smoke.resizeWindow(original);
    }
    await checkLayoutNegativeControl(peer, message, rows);
  };
  const checkChatProjectionWriteGuards = async (peer, message, reply, rows) => {
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'requestSent', messages: [reply] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected first-message command: ${command}`);
    });
    assertChatProjectionSecondUnansweredFirstMessageIsEnabled();

    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history') {
        return Promise.resolve({
          state: 'closed',
          messages: [{ ...reply, author: appBindings.current.peerId }],
        });
      }
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected closed chat command: ${command}`);
    });
    assertChatProjectionAClosedChatCanStillBeWritten();

    await checkChatProjectionSendFailures(peer, message, reply, rows);
    await checkComposerSurfaceMatrix(peer, message, reply, rows);
    await checkConversationLayoutMatrix(peer, message, reply, rows);
  };
  const checkSubmittedDraft = async (peer, message, rows) => {
    const pending = smoke.pendingSmokeCall();
    const call = (command) => {
      if (command === 'send_chat_text') return pending.call();
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [message] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw Error(`Unexpected submitted draft command: ${command}`);
    };
    await appBindings.openChat(peer, call);
    appBindings.chatInput.value = 'submitted draft';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    await appApi.composerShown;
    const sending = appBindings.sendChatText(call);
    await smoke.waitForSignal('text submission started', pending.started);
    appBindings.chatInput.value = 'newer draft';
    pending.resolve({ id: [2], queued: 'nodeFailed' });
    await sending;
    if (
      appBindings.chatInput.value !== 'newer draft' ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.queued']
    )
      throw Error('Committed submission cleared a newer draft or inferred delivery from history');
  };
  const checkChatProjectionReply = async (peer, message, rows) => {
    appBindings.chatInput.value = 'reply';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    await appApi.composerShown;
    let sentArgs;
    const reply = {
      author: appBindings.current.peerId,
      id: [1],
      text: 'reply',
      deleted: false,
      sentAtMs: null,
    };
    await appBindings.sendChatText((command, args) => {
      if (command === 'send_chat_text') {
        sentArgs = args;
        return Promise.resolve({ id: [1], queued: null });
      }
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [message, reply] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows')
        return Promise.resolve([{ ...rows[0], state: 'open', unreadCount: 0 }]);
      throw new Error(`unexpected reply command: ${command}`);
    });
    assertChatProjectionReplyDidNotOpenConversationOrRemove(sentArgs, peer);

    await checkSubmittedDraft(peer, message, rows);
    await checkChatProjectionWriteGuards(peer, message, reply, rows);
  };
  const checkOverviewFailure = async (rows, failingCommand, messageKey) => {
    await appApi.showChats((command) => {
      if (command === failingCommand)
        return Promise.reject(new Error('controlled overview failure'));
      if (command === 'receive_mail') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      if (command === 'liked_you') return Promise.resolve([]);
      throw new Error(`unexpected Chats command: ${command}`);
    });
    if (
      document.getElementById('chats-status').textContent !== appApi.strings[messageKey] ||
      !document.querySelector('#chats-requests button') ||
      !document.querySelector('#chat-list button')
    ) {
      throw new Error(`${failingCommand} failure did not keep saved chats with the retry message`);
    }
  };
  const checkRequestGeometry = (count) => {
    const content = document.getElementById('chats-requests');
    const heading = content.nextElementSibling;
    const badge = document.getElementById('chats-requests-count');
    const liked = document.getElementById('chats-liked-count').getBoundingClientRect();
    const bounds = badge.getBoundingClientRect();
    const gap = heading.getBoundingClientRect().top - content.getBoundingClientRect().bottom;
    const sectionSpace = Number.parseFloat(getComputedStyle(heading).getPropertyValue('--space-5'));
    const range = document.createRange();
    range.selectNodeContents(badge);
    const label = range.getBoundingClientRect();
    if (
      badge.textContent !== String(count) ||
      Math.abs(bounds.height - liked.height) > 1 ||
      (count < 10 ? Math.abs(bounds.width - bounds.height) > 1 : bounds.width <= bounds.height) ||
      Math.abs(label.left + label.width / 2 - (bounds.left + bounds.width / 2)) > 1 ||
      Math.abs(gap - sectionSpace) > 1
    ) {
      throw new Error(
        `Invalid Chats geometry for ${count} requests: ${bounds.width}×${bounds.height}, gap ${gap}`,
      );
    }
  };
  const checkEmptyRequests = async () => {
    await appApi.showChats((command) => {
      if (command === 'receive_mail') return Promise.resolve(0);
      if (command === 'chat_rows' || command === 'liked_you') return Promise.resolve([]);
      throw new Error(`unexpected empty Chats command: ${command}`);
    });
    const requests = document.getElementById('chats-requests');
    if (requests.textContent !== appApi.strings['chats.noRequests']) {
      throw new Error('Empty message requests did not show the localized explanation');
    }
    checkRequestGeometry(0);
    const explanation = document.createRange();
    explanation.selectNodeContents(requests);
    const width = explanation.getBoundingClientRect().width;
    const previousWidth = requests.style.maxWidth;
    requests.style.maxWidth = `${width / 2}px`;
    try {
      if (explanation.getClientRects().length < 2) {
        throw new Error('Empty request explanation did not wrap');
      }
      checkRequestGeometry(0);
    } finally {
      requests.style.maxWidth = previousWidth;
    }
  };
  const checkPopulatedRequests = async (request) => {
    const many = Array.from({ length: 12 }, (_, index) => ({
      ...request,
      peerId: (index + 1).toString(16).padStart(64, '0'),
    }));
    await appApi.showChats((command) => {
      if (command === 'receive_mail') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(many);
      if (command === 'liked_you' || command === 'contact_names') return Promise.resolve([]);
      throw new Error(`unexpected populated Chats command: ${command}`);
    });
    checkRequestGeometry(many.length);
  };
  const openRaceChat = async (peer, message, rows) => {
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [message] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      throw new Error(`unexpected overview detail command: ${command}`);
    });
  };
  const checkOverviewStatusRace = async (peer, message, rows) => {
    const found = { peerId: peer, place: '', draft: { photos: [] } };
    for (const test of [
      { found: [], expected: 'chats.none', network: true },
      { found: [found], expected: 'chats.count', network: true },
      { error: 'storage', expected: 'chats.receiveFailed', network: true },
      { error: 'notConnected', expected: 'chats.notConnected', network: false },
    ]) {
      const held = smoke.pendingSmokeCall();
      const overview = appApi.showChats((command) => {
        if (command === 'receive_mail') return held.call();
        if (command === 'chat_rows') return Promise.resolve(rows);
        if (command === 'liked_you') return Promise.resolve(test.found ?? []);
        throw new Error(`unexpected overview race command: ${command}`);
      });
      await openRaceChat(peer, message, rows);
      held.resolve(test.error ?? 0);
      await overview;
      if (byId('chats-status').textContent !== appApi.strings['chats.ready'])
        throw new Error(`${test.expected} overwrote the opened conversation status`);
      if (byId('chats-open-network').hidden !== true)
        throw new Error('overview Network recovery appeared over the conversation');
      byId('chat-back').click();
      await appApi.showChats((command) => {
        if (command === 'receive_mail') return Promise.resolve(test.error ?? 0);
        if (command === 'chat_rows') return Promise.resolve(rows);
        if (command === 'liked_you') return Promise.resolve(test.found ?? []);
        throw new Error(`unexpected overview restore command: ${command}`);
      });
      if (byId('chats-status').textContent !== appApi.strings[test.expected])
        throw new Error('Back did not restore the current overview status');
      if (byId('chats-open-network').hidden !== test.network)
        throw new Error('Back did not restore the appropriate Network recovery');
      await openRaceChat(peer, message, rows);
    }
  };
  const checkChatProjectionBody = async (peer, message, rows) => {
    await openArea('chats-area');
    await appApi.chatsDone;
    await checkEmptyRequests();
    await appApi.showChats((command) => {
      if (command === 'receive_mail') return Promise.reject('notConnected');
      if (command === 'chat_rows') return Promise.resolve(rows);
      if (command === 'liked_you') return Promise.reject('notConnected');
      throw new Error(`unexpected Chats command: ${command}`);
    });
    assertChatProjectionLocalChatsRowsDisappearedWhenTheNode(
      document.querySelector('#chats-requests button'),
      document.querySelector('#chat-list button'),
    );
    await checkPopulatedRequests(rows[0]);
    await checkOverviewFailure(rows, 'receive_mail', 'chats.receiveFailed');
    await checkOverviewFailure(rows, 'liked_you', 'chats.likedLoadFailed');
    await checkOverviewFailure(rows, 'chat_rows', 'chats.rowsFailed');
    let marked = false;
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'requestReceived', messages: [message] });
      if (command === 'mark_chat_read') {
        marked = true;
        return Promise.resolve(1);
      }
      if (command === 'chat_rows')
        return Promise.resolve([{ ...rows[0], unreadCount: 0 }, rows[1]]);
      throw new Error(`unexpected chat command: ${command}`);
    });
    assertChatProjectionChatHistoryDidNotClearLocalUnread(marked);
    await checkChatProjectionReply(peer, message, rows);
  };
  const assertSingleFirstMessageInstruction = () => {
    const thread = document.getElementById('chat-messages');
    const state = document.getElementById('chat-state');
    if (
      thread.textContent !== appApi.strings['chats.firstMessageLimit'] ||
      !state.hidden ||
      state.textContent
    ) {
      throw new Error('Empty first conversation did not show only the one-message limit');
    }
  };
  const checkFirstMessageMenu = () => {
    smoke.checkChatMenuChrome();
    const more = document.getElementById('chat-more');
    if (document.getElementById('chat-block').getClientRects().length) {
      throw new Error('First message exposed a detached Block action');
    }
    more.click();
    const visible = [...document.getElementById('chat-menu').querySelectorAll('button')].filter(
      (item) => item.getAttribute('role') === 'menuitem' && !item.hidden && !item.disabled,
    );
    if (visible.length !== 1 || visible[0].id !== 'chat-block') {
      throw new Error('First-message menu is not Block only');
    }
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    if (!document.getElementById('chat-menu').hidden || document.activeElement !== more) {
      throw new Error('First-message menu did not close with focus restoration');
    }
  };
  const assertFirstMessageFirstMessageDetailDidNotOpen = (found) => {
    if (
      appBindings.activeChat?.peerId !== found.peerId ||
      appBindings.activeChat.state !== 'none' ||
      appBindings.chatInput.disabled ||
      !document.getElementById('chat-clear').hidden
    ) {
      throw new Error('first-message detail did not open');
    }
    assertSingleFirstMessageInstruction();
    checkFirstMessageMenu();
    const state = document.getElementById('chat-state');
    state.hidden = false;
    state.textContent = appApi.strings['chats.state.none'];
    let rejected = false;
    try {
      assertSingleFirstMessageInstruction();
    } catch {
      rejected = true;
    }
    state.hidden = true;
    state.textContent = '';
    if (!rejected) throw new Error('Duplicate first-message copy passed its negative control');
  };
  const assertFirstMessageFirstTextDidNotCreateAPending = (sent, found) => {
    if (
      sent.peerId !== found.peerId ||
      sent.text !== 'first text' ||
      appBindings.activeChat.state !== 'requestSent' ||
      !appBindings.chatInput.disabled ||
      !document.querySelector('#chat-list button')
    ) {
      throw new Error('first text did not create a pending request row');
    }
  };
  const checkFirstMessage = async () => {
    await openArea('search-area');
    const found = {
      peerId: 'a'.repeat(64),
      draft: { birthYear: null, birthMonth: null, birthDay: null },
      place: '',
    };
    const card = appBindings.resultCard(found, 'first-message-profile');
    appBindings.searchResults.append(card);
    appBindings.openFound(found, card, () => Promise.resolve({ ours: false, matched: false }));
    const messageButton = document.getElementById('view-message');
    if (messageButton.disabled) throw new Error('Found profile cannot start a message');
    messageButton.click();
    await appApi.chatOpened;
    assertFirstMessageFirstMessageDetailDidNotOpen(found);
    appBindings.chatInput.value = 'first text';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    await appApi.composerShown;
    let sent;
    const own = {
      author: appBindings.current.peerId,
      id: [7],
      text: 'first text',
      deleted: false,
      sentAtMs: null,
    };
    await appBindings.sendChatText((command, args) => {
      if (command === 'send_chat_text') {
        sent = args;
        return Promise.resolve({ id: [7], queued: null });
      }
      if (command === 'chat_history')
        return Promise.resolve({ state: 'requestSent', messages: [own] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows')
        return Promise.resolve([
          {
            peerId: found.peerId,
            state: 'requestSent',
            lastMessage: own,
            preview: { body: { kind: 'text', text: own.text }, forwarded: false, sentAtMs: null },
            unreadCount: 0,
          },
        ]);
      throw new Error(`unexpected first text command: ${command}`);
    });
    assertFirstMessageFirstTextDidNotCreateAPending(sent, found);
    let second = 0;
    await appApi.composerShown;
    await appBindings.sendChatText(() => {
      second += 1;
      throw new Error('second request sent');
    });
    if (second) throw new Error('second unanswered text was sent');
    appBindings.showArea('search-area');
    appBindings.closeFound();
  };
  const assertClearChatClearChatConfirmationMissing = () => {
    if (
      !appBindings.clearDialog.open ||
      !['chats.clearWarning', 'chats.clearPendingWarning'].every((key) =>
        appBindings.clearDialog.textContent.includes(appApi.strings[key]),
      )
    ) {
      throw new Error('Clear chat confirmation missing');
    }
  };
  const assertClearChatFailedClearLostChat = () => {
    if (
      !appBindings.clearDialog.open ||
      appBindings.clearError.textContent !== appApi.strings['chats.clearFailed'] ||
      !appBindings.chatMessages.textContent.includes('private')
    )
      throw new Error('failed Clear lost chat');
  };
  const assertClearChatClearDidNotKeepTheEmptyConversation = (clearCalls) => {
    if (
      clearCalls !== 1 ||
      appBindings.clearDialog.open ||
      appBindings.chatMessages.textContent !== '' ||
      document.getElementById('chat-cleared').hidden ||
      appBindings.activeChat.state !== 'open' ||
      !document.querySelector('#chat-list button[data-peer-id]')
    ) {
      throw new Error('Clear did not keep the empty conversation');
    }
  };
  const clearChatFixture = () => {
    const peer = 'c'.repeat(64);
    const message = { author: peer, id: [3], text: 'private', deleted: false, sentAtMs: null };
    const row = {
      peerId: peer,
      state: 'open',
      lastMessage: message,
      preview: {
        body: { kind: 'text', text: message.text },
        forwarded: false,
        sentAtMs: message.sentAtMs,
      },
      unreadCount: 0,
    };
    const history = { state: 'open', messages: [message] };
    const open = (currentHistory) =>
      appBindings.openChat(peer, (command) => {
        if (command === 'chat_history') return Promise.resolve(currentHistory);
        if (command === 'mark_chat_read') return Promise.resolve(0);
        if (command === 'chat_rows') return Promise.resolve([row]);
        throw new Error(`unexpected clear setup: ${command}`);
      });
    return { peer, message, row, history, open };
  };
  const checkClearChat = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const { row, history, open } = clearChatFixture();
    await open(history);
    document.getElementById('chat-clear').click();
    assertClearChatClearChatConfirmationMissing();
    appBindings.clearCancel.click();
    if (appBindings.clearDialog.open || !appBindings.chatMessages.textContent.includes('private')) {
      throw new Error('Cancel cleared the chat');
    }
    document.getElementById('chat-clear').click();
    await appBindings.clearChat((command) => {
      if (command === 'clear_chat') return Promise.reject('diskFailed');
      throw new Error(`unexpected failed clear: ${command}`);
    });
    assertClearChatFailedClearLostChat();
    let clearCalls = 0;
    await appBindings.clearChat((command) => {
      if (command === 'clear_chat') {
        clearCalls += 1;
        return Promise.resolve(1);
      }
      if (command === 'chat_history') return Promise.resolve({ state: 'open', messages: [] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows')
        return Promise.resolve([
          {
            ...row,
            lastMessage: null,
            preview: { body: { kind: 'empty' }, forwarded: false, sentAtMs: null },
          },
        ]);
      throw new Error(`unexpected clear command: ${command}`);
    });
    assertClearChatClearDidNotKeepTheEmptyConversation(clearCalls);
    document.getElementById('chat-clear').click();
    const finishClearCall = smoke.pendingSmokeCall();
    const oldClear = appBindings.clearChat(() => finishClearCall.call());
    const readyState = appBindings.current;
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    finishClearCall.resolve(0);
    await oldClear;
    if (appBindings.clearDialog.open || !document.getElementById('chat-cleared').hidden) {
      throw new Error('old Clear repainted new identity');
    }
  };
  const assertChatBlockRequestBlockControlMissing = () => {
    if (
      document.getElementById('request-block').hidden ||
      !document.getElementById('chat-block').hidden
    ) {
      throw new Error('request Block control missing');
    }
  };
  const assertChatBlockFailedBlockHidTheChat = () => {
    if (
      appBindings.chatDetail.hidden ||
      !appBindings.chatRequests.querySelector('button') ||
      document.getElementById('chats-status').textContent !== appApi.strings['chats.blockFailed']
    ) {
      throw new Error('failed Block must keep the chat open and show the localized error');
    }
  };
  const assertChatBlockBlockedPeerStayedInChatsOrRevocation = () => {
    if (
      !appBindings.chatDetail.hidden ||
      appBindings.chatRequests.querySelector('button') ||
      document.getElementById('chats-status').textContent !==
        appApi.strings['chats.blocked.pending']
    ) {
      throw new Error('blocked peer stayed in Chats or revocation was overstated');
    }
  };
  const checkChatBlock = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const peer = 'b'.repeat(64);
    const message = { author: peer, id: [4], text: 'request', deleted: false, sentAtMs: null };
    const row = {
      peerId: peer,
      state: 'requestReceived',
      lastMessage: message,
      preview: {
        body: { kind: 'text', text: message.text },
        forwarded: false,
        sentAtMs: message.sentAtMs,
      },
      unreadCount: 1,
    };
    const open = (state) =>
      appBindings.openChat(peer, (command) => {
        if (command === 'chat_history') return Promise.resolve({ state, messages: [message] });
        if (command === 'mark_chat_read') return Promise.resolve(0);
        if (command === 'chat_rows') return Promise.resolve([row]);
        throw new Error(`unexpected block setup: ${command}`);
      });
    appBindings.renderChatRows([row]);
    await open('requestReceived');
    assertChatBlockRequestBlockControlMissing();
    await appBindings.blockChat((command) => {
      if (command === 'block_peer') return Promise.reject('diskFailed');
      throw new Error(`unexpected failed block: ${command}`);
    });
    assertChatBlockFailedBlockHidTheChat();
    await open('open');
    if (document.getElementById('chat-block').hidden) throw new Error('open chat Block missing');
    await appBindings.blockChat((command) => {
      if (command === 'block_peer')
        return Promise.resolve({ revocation: 'pending', detail: 'offline' });
      if (command === 'chat_rows') return Promise.resolve([]);
      throw new Error(`unexpected successful block: ${command}`);
    });
    assertChatBlockBlockedPeerStayedInChatsOrRevocation();
    await open('open');
    const finishBlockCall = smoke.pendingSmokeCall();
    const oldBlock = appBindings.blockChat((command) =>
      command === 'block_peer' ? finishBlockCall.call() : Promise.resolve([]),
    );
    const readyState = appBindings.current;
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    finishBlockCall.resolve({ revocation: 'confirmed' });
    await oldBlock;
    if (!appBindings.chatDetail.hidden) throw new Error('old Block repainted new identity');
  };
  const checkChatProjection = async () => {
    const peer = 'd'.repeat(64);
    const other = 'e'.repeat(64);
    const message = {
      author: peer,
      text: peerMessage,
      deleted: false,
      sentAtMs: 1_700_000_000_000,
    };
    const rows = [
      {
        peerId: peer,
        state: 'requestReceived',
        lastMessage: message,
        preview: {
          body: { kind: 'text', text: message.text },
          forwarded: false,
          sentAtMs: message.sentAtMs,
        },
        unreadCount: 2,
      },
      {
        peerId: other,
        state: 'open',
        lastMessage: { text: null, deleted: true, sentAtMs: null },
        preview: { body: { kind: 'deleted' }, forwarded: false, sentAtMs: null },
        unreadCount: 0,
      },
    ];
    await checkOverviewStatusRace(peer, message, rows);
    await checkChatProjectionBody(peer, message, rows);
  };
  smoke.uiSmokeChatList = Object.freeze({
    checkChatProjection,
    checkEmptyRequests,
    checkFirstMessage,
    checkClearChat,
    checkChatBlock,
  });
}
