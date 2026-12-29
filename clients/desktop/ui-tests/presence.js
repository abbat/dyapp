// Active recently: the mocked smoke and the two-client steps it adds to the live scenario.
const presenceRow = (peerId, activeRecently) => ({
  peerId,
  state: 'open',
  lastMessage: null,
  preview: { body: { kind: 'empty' }, forwarded: false, sentAtMs: null },
  unreadCount: 0,
  activeRecently,
});
const checkChatPresence = async () => {
  await openArea('chats-area');
  await appApi.chatsDone;
  const peer = '6'.repeat(64);
  const mark = appApi.strings['chats.active'];
  const header = document.getElementById('chat-presence');
  let activeRecently = true;
  const sent = [];
  const call = (command) => {
    sent.push(command);
    if (command === 'chat_history') {
      return Promise.resolve({ state: 'open', messages: [], activeRecently });
    }
    if (command === 'chat_rows') {
      return Promise.resolve([presenceRow(peer, activeRecently)]);
    }
    return Promise.resolve(0);
  };
  await appApi.mailUpdated(0, call);
  if (!liveRow('chat-list', peer)?.textContent.includes(mark)) {
    throw new Error('row has no mark');
  }
  await appBindings.openChat(peer, call);
  if (header.hidden || header.textContent !== mark) {
    throw new Error('chat has no presence mark');
  }
  await smoke.shot('chat-presence');
  activeRecently = false;
  await appApi.mailUpdated(0, call);
  if (!header.hidden) {
    throw new Error('an old presence stayed in the chat');
  }
  document.getElementById('chat-back').click();
  await appApi.mailUpdated(0, call);
  if (liveRow('chat-list', peer).textContent.includes(mark)) {
    throw new Error('a pass with no new mail kept an old presence in the row');
  }
  await appApi.mailUpdated(0, () => Promise.resolve([]));

  const shown = appApi.announcePresence;
  const focus = async () => {
    sent.length = 0;
    let pass;
    appApi.announcePresence = () => {
      pass = shown(call);
    };
    window.dispatchEvent(new Event('focus'));
    appApi.announcePresence = shown;
    await pass;
    return sent.includes('announce_presence');
  };
  Object.defineProperty(document, 'hidden', { configurable: true, value: true });
  const hidden = await focus();
  delete document.hidden;
  if (hidden) {
    throw new Error('a hidden window sent presence');
  }
  if (!(await focus())) {
    throw new Error('coming to the foreground sent no presence');
  }
  const failed = shown(() => {
    throw new Error('offline');
  });
  await failed;
};
// A failed send that stayed stored is pending; one that left nothing stored remains a failure.
const checkLikePending = async () => {
  const peerId = '7'.repeat(64);
  const found = { peerId, draft: { attributes: {} } };
  const card = document.createElement('button');
  appBindings.searchResults.append(card);
  for (const [ours, expected, code = 'notConnected'] of [
    [true, 'view.like.pending'],
    [false, 'view.like.notConnected'],
    [false, 'view.like.checkClock', 'checkClock'],
  ]) {
    appBindings.openFound(found, card, () => Promise.resolve({ ours: false, matched: false }));
    await appBindings.sendLike(true, (command) =>
      command === 'like_peer' ? Promise.reject(code) : Promise.resolve({ ours, matched: false }),
    );
    if (appBindings.viewStatus.textContent !== appApi.strings[expected]) {
      throw new Error(`failed like shows ${appBindings.viewStatus.textContent}`);
    }
  }
  appBindings.closeFound();
  card.remove();
};
const liveMatched = async (peer) =>
  (await appBindings.invoke('peer_likes', { peerId: peer })).matched;
// One more than the old mailbox limit of 100, so the last text only arrives past that limit.
const FLOOD_TEXTS = 102;
const FLOOD_STEP_MS = 60_000;
const floodSeries = Array.from({ length: FLOOD_TEXTS }, (_, index) => `flood ${index}`);
const missingFloodTexts = async (peer) => {
  const history = new Set(await liveHistory(peer));
  return floodSeries.filter((text) => !history.has(text));
};
const waitForFloodAcceptance = async (peer, texts, initialError) => {
  const undelivered = async () => {
    const { messages } = await appBindings.invoke('chat_history', { peerId: peer });
    const deliveryByText = new Map(messages.map(({ text, delivery }) => [text, delivery]));
    return texts.flatMap((text) => {
      if (!deliveryByText.has(text)) {
        return [{ text, delivery: 'missing' }];
      }
      const delivery = deliveryByText.get(text);
      return delivery === 'nodeAccepted' || delivery === 'deviceReceived'
        ? []
        : [{ text, delivery: delivery ?? 'unknown' }];
    });
  };
  let pending = await undelivered();
  let lastReceive = 'not run';
  let deadline = performance.now() + 30_000;
  while (pending.length > 0 && performance.now() < deadline) {
    try {
      await appBindings.invoke('receive_mail');
      lastReceive = 'completed';
    } catch (error) {
      if (String(error) !== 'node replied NotFound') {
        throw error;
      }
      lastReceive = String(error);
    }
    const current = await undelivered();
    if (current.length < pending.length) {
      deadline = performance.now() + 30_000;
    }
    pending = current;
  }
  if (pending.length > 0) {
    const counts = new Map();
    for (const { delivery } of pending) {
      counts.set(delivery, (counts.get(delivery) ?? 0) + 1);
    }
    const states = [...counts].map(([delivery, count]) => `${delivery}: ${count}`).join(', ');
    throw new Error(
      `node acceptance pending for ${pending.length} texts, starting with ${pending[0].text}; ` +
        `delivery states: ${states}; last receive: ${lastReceive}` +
        (initialError ? `; initial write: ${initialError}` : ''),
    );
  }
};
const presenceSteps = {
  'presence-like': async (peer) => {
    await liveFound(peer);
    await liveLikes(peer, false);
    document.getElementById('view-like').click();
    await appApi.likeDone;
  },
  'presence-pass': async (peer) => {
    await liveChats(() => liveRow('chats-liked-list', peer), 'the like to pass');
    liveRow('chats-liked-list', peer).click();
    document.getElementById('view-pass').click();
    await appApi.passDone;
    if (
      document.getElementById('view-unpass').hidden ||
      !document.getElementById('view-like').hidden
    ) {
      throw new Error('the pass left the profile actions unchanged');
    }
    document.getElementById('view-back').click();
    await liveChats(() => !liveRow('chats-liked-list', peer), 'the pass');
    if (document.getElementById('chats-liked-count').textContent !== '0') {
      throw new Error('Liked you still counts the passed peer');
    }
    await openArea('search-area');
    document.getElementById('run-search').click();
    await appApi.searchDone;
    if (document.querySelector(`#search-results [data-peer-id="${peer}"]`)) {
      throw new Error('search showed the passed peer');
    }
    await openArea('settings', 'passed');
    await appApi.passedShown;
    document.getElementById('unpass-1').click();
    await appApi.passedShown;
    if (document.getElementById('passed-none').hidden) {
      throw new Error('undo kept the pass');
    }
    await liveChats(() => liveRow('chats-liked-list', peer), 'the undone pass');
  },
  'presence-match': async (peer) => {
    await liveChats(() => liveRow('chats-liked-list', peer), 'the second like');
    // Not through search: the other client unhid its profile, and that record waits for the window.
    liveRow('chats-liked-list', peer).click();
    document.getElementById('view-like').click();
    await appApi.likeDone;
    if (!(await liveMatched(peer))) {
      throw new Error('the second like made no match');
    }
    if (document.getElementById('view-match').hidden) {
      throw new Error('the profile did not show the mutual match');
    }
    document.getElementById('view-message').click();
    await Promise.all([appApi.chatOpened, appApi.chatsDone]);
    liveState('open');
    if (appBindings.chatInput.disabled) {
      throw new Error('the matched chat composer is disabled');
    }
  },
  'presence-send': async (peer) => {
    await openArea('chats-area');
    await livePoll(async () => {
      appApi.chatsDone = appApi.showChats();
      await appApi.chatsDone;
      return liveMatched(peer);
    }, 'the match');
    // The launch or focus send may have taken it already; either way the hour is now used.
    await appBindings.invoke('announce_presence');
    if ((await appBindings.invoke('announce_presence')) !== false) {
      throw new Error('the throttle let a resend');
    }
  },
  'presence-shown': async (peer) => {
    const mark = appApi.strings['chats.active'];
    await liveChats(() => liveRow('chat-list', peer)?.textContent.includes(mark), 'the presence');
    await liveOpen(liveRow('chat-list', peer));
    if (document.getElementById('chat-presence').hidden) {
      throw new Error('chat has no presence mark');
    }
  },
  'match-send': async (peer) => {
    await liveFound(peer);
    document.getElementById('view-message').click();
    await Promise.all([appApi.chatOpened, appApi.chatsDone]);
    liveState('open');
    await liveSend('match text');
  },
  'match-received': async (peer) => {
    await liveChats(
      () => liveRow('chat-list', peer)?.textContent.includes('match text'),
      'the text',
    );
  },
  // Stops inside the check's limit: the next run of this step goes on from the stored history, so
  // the per-send cost decides how many runs it takes, not whether the step fails.
  'flood-send': async (peer) => {
    const stop = performance.now() + FLOOD_STEP_MS;
    for (const text of await missingFloodTexts(peer)) {
      if (performance.now() >= stop) {
        break;
      }
      const { queued } = await appBindings.invoke('send_chat_text', { peerId: peer, text });
      if (queued) {
        await smoke.withTransition('flood-accept', () =>
          waitForFloodAcceptance(peer, [text], queued),
        );
      }
    }
  },
  'flood-sent': (peer) =>
    smoke.withTransition('flood-accept', () => waitForFloodAcceptance(peer, floodSeries)),
  'flood-received': (peer) =>
    smoke.withTransition('flood-receive', async () => {
      await openArea('chats-area');
      await appApi.chatsDone;
      let missing = await missingFloodTexts(peer);
      let deadline = performance.now() + 30_000;
      while (missing.length > 0 && performance.now() < deadline) {
        await appApi.showChats();
        const current = await missingFloodTexts(peer);
        if (current.length < missing.length) {
          deadline = performance.now() + 30_000;
        }
        missing = current;
      }
      if (missing.length > 0) {
        throw new Error(
          `recipient history is missing ${missing.length} texts, starting with ${missing[0]}`,
        );
      }
    }),
  'notice-send': (peer) =>
    appBindings.invoke('send_chat_text', { peerId: peer, text: '<b>notice</b> text' }),
  // Linux uses the D-Bus notification fixture; macOS and Windows inject activation at delivery.
  'notice-click': async () => {
    await openArea('settings', 'notifications');
    await appApi.showPrivacy();
    document.getElementById('notice-content-text').click();
    await appApi.privacySaved;
    // Hidden native readiness permits notices even when GTK retains its active-window flag.
    await invokeTest('ui_test_hide', { close: false, restore: false });
    await appBindings.invoke('receive_mail');
    if (!navigator.platform.startsWith('Linux')) {
      const [summary, body, open] = await invokeTest('ui_test_click_notice');
      if (!summary || body !== '<b>notice</b> text' || open !== appApi.strings['tray.open']) {
        throw new Error(`unexpected notification: ${JSON.stringify({ summary, body, open })}`);
      }
    }
    await invokeTest('ui_test_restored');
  },
};
smoke.uiSmokePresence = Object.freeze({
  checkChatPresence,
  checkLikePending,
  presenceSteps,
});
