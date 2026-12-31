const {
  checkChatProjection,
  checkEmptyRequests,
  checkFirstMessage,
  checkClearChat,
  checkChatBlock,
} = smoke.uiSmokeChatList;
const {
  checkChatEdit,
  checkChatDelete,
  checkNewDevice,
  checkChatDelivery,
  checkChatForwarded,
  checkChatForwardAction,
  checkChatLinkHosts,
  checkChatRead,
} = smoke.uiSmokeChatMessages;
const checkSavedProfilePage = async (peer, name) => {
  const panel = document.getElementById('saved-profiles');
  const rows = document.getElementById('saved-profile-rows');
  const next = document.getElementById('saved-profile-next');
  const previous = document.getElementById('saved-profile-previous');
  const input = document.getElementById('saved-profile-query');
  const advance = async (button) => {
    if (button.disabled) {
      throw new Error('Saved page navigation is unavailable');
    }
    button.click();
    await appApi.savedShown;
  };
  await openArea('search-area');
  panel.open = true;
  await appApi.showSaved(appBindings.invoke);
  if (rows.children.length !== 32 || liveRow(rows.id, peer)) {
    throw new Error('Expected 32 saved profiles before the published target');
  }
  await advance(next);
  if (rows.children.length !== 1 || !liveRow(rows.id, peer)) {
    throw new Error('Expected the published target on the second saved page');
  }
  await advance(previous);
  for (const [query, label] of [
    [peer, 'Full Peer ID'],
    [name, 'Local name'],
  ]) {
    input.value = query;
    input.dispatchEvent(new Event('input'));
    await appApi.savedShown;
    if (rows.children.length !== 1 || !liveRow(rows.id, peer)) {
      throw new Error(`${label} did not resolve uniquely`);
    }
  }
  liveRow(rows.id, peer).querySelector('button').click();
  await appApi.savedOpened;
  if (appBindings.profileView.hidden || appBindings.viewed?.found.peerId !== peer) {
    throw new Error('Saved search did not open the verified target');
  }
};
const checkLiveSavedPagination = async (peer) => {
  const peers = Array.from({ length: 32 }, (_, index) =>
    (index + 1).toString(16).padStart(64, '0'),
  );
  if (peer <= peers.at(-1)) {
    throw new Error('Published test target must sort after the fixture IDs');
  }
  const changed = [];
  const name = 'Saved pagination contact';
  const save = (peerId, favorite) => appBindings.invoke('set_favorite', { peerId, favorite });
  const rename = (contactName) =>
    appBindings.invoke('set_contact_name', { peerId: peer, name: contactName });
  await rename(name);
  try {
    for (const id of [...peers, peer]) {
      await save(id, true);
      changed.push(id);
    }
    await checkSavedProfilePage(peer, name);
  } finally {
    await rename('');
    for (const id of changed) {
      await save(id, false);
    }
  }
};
// Mail from the other client arrives on a later Chats refresh, so live checks poll for it.
const livePoll = async (check, what) => {
  for (let attempt = 0; attempt < 30; attempt += 1) {
    if (await check()) {
      return;
    }
    await new Promise((resolve) => {
      setTimeout(resolve, 500);
    });
  }
  throw new Error(`timed out waiting for ${what}`);
};
const liveChats = async (ready, what) => {
  await openArea('chats-area');
  await livePoll(async () => {
    await appApi.chatsDone;
    if (ready()) {
      return true;
    }
    appApi.chatsDone = appApi.showChats();
    return false;
  }, what);
};
const liveFound = async (peer) => {
  await openArea('search-area');
  const search = document.getElementById('run-search');
  const selector = `#search-results [data-peer-id="${peer}"]`;
  const more = document.getElementById('search-more-results');
  const deadline = performance.now() + 30_000;
  let card;
  do {
    search.click();
    await appApi.searchDone;
    card = document.querySelector(selector);
    while (!card && !more.hidden && !more.disabled && performance.now() < deadline) {
      more.click();
      await appApi.searchDone;
      card = document.querySelector(selector);
    }
  } while (!card && !search.disabled && performance.now() < deadline);
  if (!card) {
    const error = document.getElementById('search-error');
    const status = document.getElementById('search-status');
    const detail = error.hidden ? status.textContent : error.textContent.trim();
    throw new Error(`verified search did not return peer ${peer}: ${detail}`);
  }
  card.click();
};
const liveRow = (list, peer) => document.querySelector(`#${list} [data-peer-id="${peer}"]`);
const liveOpen = async (row) => {
  row.click();
  await appApi.chatOpened;
  if (appBindings.chatDetail.hidden) {
    throw new Error('chat did not open');
  }
};
const liveSend = async (text, results = ['chats.sent']) => {
  appBindings.chatInput.value = text;
  appBindings.chatInput.dispatchEvent(new Event('input'));
  await appApi.composerShown;
  document.getElementById('chat-composer').requestSubmit();
  await appApi.chatSent;
  const status = appBindings.chatComposeStatus.textContent;
  if (!results.some((key) => appApi.strings[key] === status)) {
    throw new Error(`sending "${text}" shows "${status}"`);
  }
};
const completeRecoveredPublication = async () => {
  document.getElementById('chat-compose-recovery').click();
  await appBindings.chatPublicationRecovery;
  if (byId('publish-dialog').hidden) {
    throw new Error('publication review did not open');
  }
  consent('profile-disclosure');
  consent('profile-attested');
  const published = waitForProfileStatus('profile.published', '1', 150_000);
  byId('profile-publish-confirm').click();
  await published;
  await appBindings.chatPublicationRecovery;
};
// Opens the action menu on the own message with this text.
const liveAction = (text, action) => {
  const message = [...appBindings.chatMessages.querySelectorAll('.msg.out')].find((item) =>
    item.textContent.includes(text),
  );
  message.querySelector('.message-more').click();
  [...message.querySelectorAll('[role="menuitem"]')]
    .find((button) => button.textContent === appApi.strings[action])
    .click();
};
const liveRefused = async (command, args, code) => {
  const error = await appBindings.invoke(command, args).then(() => null, String);
  if (!error || (code && error !== code)) {
    throw new Error(`${command} answered ${error}`);
  }
};
const liveHistory = async (peer) => {
  const history = await appBindings.invoke('chat_history', { peerId: peer });
  return history.messages.map((message) => message.text);
};
const liveLikes = async (peer, ours) => {
  if ((await appBindings.invoke('peer_likes', { peerId: peer })).ours !== ours) {
    throw new Error(`own like is not ${ours}`);
  }
};
const liveUnlikeShown = () =>
  livePoll(() => !document.getElementById('view-unlike').hidden, 'the stored like');
const liveState = (state) => {
  if (appBindings.activeChat?.state !== state) {
    throw new Error(`chat is ${appBindings.activeChat?.state}, not ${state}`);
  }
};
const privateContactNote = 'Моя заметка\n<mark>Private</mark>';
const openPrivateContact = async (peer) => {
  await smoke.waitForSignal('verified contact profile', liveFound(peer));
  await smoke.waitForSignal('saved favorite readback', appApi.favoriteShown);
  await smoke.waitForSignal('private note readback', appApi.noteShown);
};
const requirePrivateContact = async (peer, saved, note) => {
  const args = { peerId: peer };
  const expected = appApi.strings[saved ? 'favorites.remove' : 'favorites.add'];
  const favorite = document.getElementById('view-favorite-toggle');
  const text = document.getElementById('view-note-text');
  if (
    favorite.disabled ||
    favorite.textContent !== expected ||
    text.disabled ||
    text.value !== note ||
    (await appBindings.invoke('favorite_state', args)) !== saved ||
    (await appBindings.invoke('contact_note', args)) !== note
  ) {
    throw new Error('Private contact controls or native readback show the wrong state');
  }
};
const requireNoPublicContactAction = async (peer) => {
  await smoke.waitForSignal('contact mail receipt', appBindings.invoke('receive_mail'));
  await liveLikes(peer, false);
  const history = await appBindings.invoke('chat_history', { peerId: peer });
  if (history.state !== 'none' || history.messages.length > 0) {
    throw new Error('A private contact action created chat state');
  }
  await openArea('chats-area');
  await smoke.waitForSignal('contact Chats refresh', appApi.chatsDone);
  if (
    liveRow('chats-liked-list', peer) ||
    liveRow('chat-list', peer) ||
    liveRow('chats-requests', peer)
  ) {
    throw new Error('A private contact action created an incoming like or chat row');
  }
};
const openDeviceNoticeChat = async (peer, expected) => {
  const found = await smoke.waitForSignal(
    'verified device directory readback',
    appBindings.invoke('shared_profile', { peerId: peer }),
  );
  if (found.peerId !== peer) {
    throw new Error('Device directory returned another contact');
  }
  await openArea('chats-area');
  await smoke.waitForSignal('contact chat opening', appBindings.openChat(peer));
  const notice = document.getElementById('chat-new-device-notice');
  if (appBindings.activeChat?.peerId !== peer || notice.hidden === expected) {
    throw new Error(`Device notice for the selected contact should be ${expected}`);
  }
};
const liveReactionSubmission = async (peer, text, label, emoji) => {
  await liveChats(() => liveRow('chat-list', peer), 'the reaction target chat');
  await liveOpen(liveRow('chat-list', peer));
  const item = [...appBindings.chatMessages.querySelectorAll('.msg')].find((candidate) =>
    candidate.textContent.includes(text),
  );
  if (!item) {
    throw new Error(`Missing reaction target ${text}`);
  }
  const { controller } = await import(new URL('reactions-ui.js', document.baseURI).href);
  item.querySelector('.reaction-add').click();
  const choice = [...item.querySelectorAll('.reaction-choice')].find(
    (button) => button.getAttribute('aria-label') === appApi.strings[label],
  );
  if (!choice) {
    throw new Error(`Missing ${label} for ${text}`);
  }
  choice.click();
  await smoke.waitForSignal(label, controller.reactionSubmitted);
  const { messages } = await appBindings.invoke('chat_history', { peerId: peer });
  const target = messages.find((message) => message.text === text);
  const reaction = target?.reactions.find((candidate) => candidate.emoji === emoji);
  const removing = label.includes('.remove.');
  if (removing ? reaction : !reaction?.mine || reaction.count !== 1) {
    throw new Error(`Reaction ${label} did not update the exact target`);
  }
};
const liveReactionVisible = async (peer, present, emoji = '👍') => {
  await openArea('chats-area');
  await livePoll(async () => {
    await appBindings.invoke('receive_mail');
    await appApi.showChats();
    const { messages } = await appBindings.invoke('chat_history', { peerId: peer });
    return (
      messages.some((message) => message.reactions.some((reaction) => reaction.emoji === emoji)) ===
      present
    );
  }, `reaction presence ${present}`);
  const row = liveRow('chat-list', peer);
  if (!row || row.textContent.includes(emoji) !== present) {
    throw new Error(`Reaction preview should have presence ${present}`);
  }
  await liveOpen(row);
  const item = [...appBindings.chatMessages.querySelectorAll('.msg')].find((candidate) =>
    candidate.textContent.includes('edited text'),
  );
  if (!item) {
    throw new Error('Missing reacted message in the open chat');
  }
  const aggregate = [...item.querySelectorAll('.reaction')].find((button) =>
    button.textContent.includes(`${emoji} 1`),
  );
  if ((aggregate !== undefined) !== present) {
    throw new Error(`Reaction aggregate should have presence ${present}`);
  }
};
const liveReactionCleared = async (peer) => {
  await openArea('chats-area');
  await appApi.chatsDone;
  const { messages } = await appBindings.invoke('chat_history', { peerId: peer });
  if (messages.some((message) => message.reactions.length > 0 || message.text === 'edited text')) {
    throw new Error('Clear retained the reacted target or its reactions');
  }
};
// One step of the two-client scenario; each runs in a fresh process against the same node.
const peerSteps = {
  'device-notice-baseline': async (peer) => {
    await smoke.waitForSignal(
      'contact verification',
      appBindings.invoke('confirm_contact', { peerId: peer }),
    );
    await openDeviceNoticeChat(peer, false);
    if (!(await appBindings.invoke('contact_verified', { peerId: peer }))) {
      throw new Error('The original device was not verified');
    }
  },
  'device-notice-ack': async (peer) => {
    await openDeviceNoticeChat(peer, true);
    if (await appBindings.invoke('contact_verified', { peerId: peer })) {
      throw new Error('Adding a device did not clear the old verification mark');
    }
    await smoke.waitForSignal('device notice acknowledgement', appBindings.acknowledgeDevice());
    if (!document.getElementById('chat-new-device-notice').hidden) {
      throw new Error('Acknowledging the intended notice left it visible');
    }
  },
  'device-notice-reopen': (peer) => openDeviceNoticeChat(peer, false),
  'private-contact-save': async (peer) => {
    await openPrivateContact(peer);
    await requirePrivateContact(peer, false, '');
    const text = document.getElementById('view-note-text');
    text.value = privateContactNote;
    text.dispatchEvent(new Event('input'));
    await smoke.waitForSignal('native private note save', appApi.saveContactNote());
    await smoke.waitForSignal('native favorite save', appApi.toggleFavorite());
    await requirePrivateContact(peer, true, privateContactNote);
    await requireNoPublicContactAction(peer);
  },
  'private-contact-clear': async (peer) => {
    await openPrivateContact(peer);
    await requirePrivateContact(peer, true, privateContactNote);
    await smoke.waitForSignal('native private note clear', appApi.saveContactNote(true));
    await smoke.waitForSignal('native favorite remove', appApi.toggleFavorite());
    await requirePrivateContact(peer, false, '');
    await requireNoPublicContactAction(peer);
  },
  'private-contact-untouched': async (peer) => {
    const args = { peerId: peer };
    if (
      (await appBindings.invoke('favorite_state', args)) ||
      (await appBindings.invoke('contact_note', args)) !== ''
    ) {
      throw new Error('The receiving identity sees the other identity’s private contact state');
    }
    await requireNoPublicContactAction(peer);
  },
  like: async (peer) => {
    await liveFound(peer);
    await liveLikes(peer, false);
    document.getElementById('view-like').click();
    await appApi.likeDone;
    const status = document.getElementById('view-status').textContent;
    if (
      document.getElementById('view-unlike').hidden ||
      !document.getElementById('view-like').hidden ||
      !document.getElementById('view-match').hidden ||
      status
    ) {
      throw new Error(`Like left the wrong profile actions: ${status}`);
    }
  },
  'like-restart': async (peer) => {
    await liveFound(peer);
    await liveUnlikeShown();
    await openArea('chats-area');
    await appApi.chatsDone;
    if (liveRow('chats-liked-list', peer)) {
      throw new Error('own like shown in own Liked you');
    }
  },
  'liked-you': async (peer) => {
    await liveChats(() => liveRow('chats-liked-list', peer), 'the like');
    if (document.getElementById('chats-liked-count').textContent !== '1') {
      throw new Error('Liked you count is not 1');
    }
    await liveLikes(peer, false);
  },
  unlike: async (peer) => {
    await liveFound(peer);
    await liveUnlikeShown();
    const unlike = document.getElementById('view-unlike');
    const dialog = document.getElementById('unlike-dialog');
    unlike.click();
    if (!dialog.open || !dialog.textContent.includes(appApi.strings['unlike.text'])) {
      throw new Error('Unlike did not show its confirmation and warning');
    }
    document.getElementById('unlike-cancel').click();
    if (dialog.open) {
      throw new Error('Unlike cancel left the confirmation open');
    }
    await liveLikes(peer, true);
    unlike.click();
    appBindings.closeFound();
    if (dialog.open) {
      throw new Error('Retiring the profile left an active confirmation');
    }
    await liveFound(peer);
    await liveUnlikeShown();
    document.getElementById('unlike-confirm').click();
    await liveLikes(peer, true);
    unlike.click();
    document.getElementById('unlike-confirm').click();
    await appApi.likeDone;
    if (document.getElementById('view-like').hidden) {
      throw new Error('Unlike kept the like');
    }
  },
  'liked-gone': async (peer) => {
    await liveChats(() => !liveRow('chats-liked-list', peer), 'the unlike');
    if (document.getElementById('chats-liked-count').textContent !== '0') {
      throw new Error('Liked you count is not 0');
    }
  },
  'chat-unpublished': async (peer) => {
    await openArea('search-area');
    const [found] = await appBindings.withPlaces([
      await appBindings.invoke('shared_profile', { peerId: peer }),
    ]);
    appBindings.openFound(found, document.getElementById('run-search'));
    document.getElementById('view-message').click();
    await Promise.all([appApi.chatOpened, appApi.chatsDone]);
    liveState('none');
    appBindings.chatInput.value = 'first text';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    await appApi.composerShown;
    document.getElementById('chat-composer').requestSubmit();
    await appApi.chatSent;
    if (
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.ownUnpublished'] ||
      appBindings.chatComposeStatus.getAttribute('role') !== 'alert' ||
      appBindings.chatComposeRecovery.hidden ||
      (await liveHistory(peer)).length > 0
    ) {
      throw new Error('own draft0 did not refuse the first text before staging');
    }
    await completeRecoveredPublication();
    liveState('none');
    if (appBindings.chatInput.value !== 'first text' || appBindings.chatInput.disabled) {
      throw new Error('publication did not restore the first-text draft');
    }
    await liveSend('first text');
    liveState('requestSent');
    await liveRefused('send_chat_text', { peerId: peer, text: 'second text' });
    if ((await liveHistory(peer)).join() !== 'first text') {
      throw new Error('publication retry did not create exactly one request');
    }
  },
  'chat-first': async (peer) => {
    await openArea('search-area');
    const [found] = await appBindings.withPlaces([
      await appBindings.invoke('shared_profile', { peerId: peer }),
    ]);
    if (found.peerId !== peer) {
      throw new Error('Opened the wrong peer profile');
    }
    appBindings.openFound(found, document.getElementById('run-search'));
    document.getElementById('view-message').click();
    await Promise.all([appApi.chatOpened, appApi.chatsDone]);
    liveState('none');
    if (!document.getElementById('chat-clear').hidden) {
      throw new Error('Clear shown without a chat');
    }
    await liveSend('first text');
    liveState('requestSent');
    if (
      !appBindings.chatInput.disabled ||
      document.getElementById('chat-first-notice').hidden ||
      !liveRow('chat-list', peer)
    ) {
      throw new Error('the first text left no pending request');
    }
    await liveRefused('send_chat_text', { peerId: peer, text: 'second text' });
    if ((await liveHistory(peer)).join() !== 'first text') {
      throw new Error('second text was stored');
    }
  },
  'chat-reply': async (peer) => {
    await liveChats(() => liveRow('chats-requests', peer), 'the request');
    if (!liveRow('chats-requests', peer).querySelector('.meta .badge')) {
      throw new Error('request row has no unread badge');
    }
    await liveOpen(liveRow('chats-requests', peer));
    liveState('requestReceived');
    if (
      !appBindings.chatMessages.textContent.includes('first text') ||
      document.getElementById('chat-request-notice').hidden ||
      document.getElementById('request-block').hidden ||
      !document.getElementById('chat-block').hidden
    ) {
      throw new Error('request view is incomplete');
    }
    await liveSend('reply text');
    liveState('open');
    if (liveRow('chats-requests', peer) || !liveRow('chat-list', peer)) {
      throw new Error('the reply did not move the row');
    }
  },
  'forward-send': async (peer) => {
    await liveChats(
      () =>
        liveRow('chat-list', peer) &&
        [...document.querySelectorAll('#chat-list [data-peer-id]')].some(
          (row) => row.dataset.peerId !== peer && row.textContent.includes('reply text'),
        ),
      'both forwarding conversations',
    );
    await liveOpen(liveRow('chat-list', peer));
    const source = [
      ...appBindings.chatMessages.querySelectorAll('.msg:not(.out):not(.deleted)'),
    ].find((item) => item.textContent.includes('reply text'));
    const action = [...(source?.querySelectorAll('[role="menuitem"]') ?? [])].find(
      (button) => button.textContent === appApi.strings['chats.forward'],
    );
    if (!action) {
      throw new Error('Received reply has no Forward action');
    }
    source.querySelector('.message-more').click();
    action.click();
    const { forwardDialog, forwardSelect, forwardConfirm } = appBindings;
    if (!forwardDialog.open || forwardSelect.options.length !== 1 || forwardConfirm.disabled) {
      throw new Error('Forward picker did not offer the independent open chat');
    }
    const target = forwardSelect.value;
    forwardConfirm.click();
    await appApi.chatForwarded;
    const committed = ['chats.forwardSent', 'chats.forwardQueued'].some(
      (key) => appBindings.chatComposeStatus.textContent === appApi.strings[key],
    );
    if (!committed || forwardDialog.open || appBindings.activeChat?.peerId !== target) {
      throw new Error('Forward did not commit and open the destination chat');
    }
  },
  'forward-received': async (peer) => {
    await openArea('chats-area');
    const deadline = performance.now() + 30_000;
    do {
      await appApi.showChats();
      const history = await appBindings.invoke('chat_history', { peerId: peer });
      const received = history.messages.some(
        (message) => message.author === peer && message.forwarded && message.text === 'reply text',
      );
      const row = liveRow('chat-list', peer);
      if (received && row) {
        await liveOpen(row);
        if (!appBindings.chatMessages.textContent.includes(appApi.strings['chats.forwarded'])) {
          throw new Error('Received forward is missing its label');
        }
        return;
      }
    } while (performance.now() < deadline);
    throw new Error('Timed out waiting for the authenticated forward and its chat row');
  },
  'saved-profile-pagination': checkLiveSavedPagination,
  'profile-view-send': async (peer) => {
    const privacy = await appBindings.invoke('privacy_settings');
    await appBindings.invoke('set_privacy', { privacy: { ...privacy, sendViews: true } });
    try {
      await liveFound(peer);
      await appApi.profileViewDone;
    } finally {
      await appBindings.invoke('set_privacy', { privacy });
    }
  },
  'profile-view-receive': async (peer) => {
    if ((await appBindings.invoke('privacy_settings')).sendViews) {
      throw new Error('the receiver must have profile view sending off');
    }
    const deadline = performance.now() + 20_000;
    const receive = async () => {
      while (performance.now() < deadline) {
        await appBindings.invoke('receive_mail');
        const page = await appBindings.invoke('received_profile_views', {
          query: peer,
          cursor: null,
        });
        if (page.entries.some((entry) => entry.target === peer)) {
          return;
        }
      }
      throw new Error('the private profile view did not arrive');
    };
    await smoke.waitForSignal('private profile view delivery', receive());
    await openArea('settings', 'views');
    await appApi.receivedViews.viewsShown;
    if (!document.getElementById('received-views-rows').textContent.includes(peer)) {
      throw new Error('the received profile view was not shown');
    }
    const likes = await appBindings.invoke('peer_likes', { peerId: peer });
    const rows = await appBindings.invoke('chat_rows');
    const liked = await appBindings.invoke('liked_you');
    if (likes.ours || likes.matched || rows.some((row) => row.peerId === peer)) {
      throw new Error('a private view changed chat or match state');
    }
    if (liked.some((profile) => profile.peerId === peer)) {
      throw new Error('a private view created an incoming like');
    }
  },
  'chat-open': async (peer) => {
    await liveChats(
      () => liveRow('chat-list', peer)?.textContent.includes('reply text'),
      'the reply',
    );
    const privacy = await appBindings.invoke('privacy_settings');
    await appBindings.invoke('set_privacy', { privacy: { ...privacy, sendReadReceipts: true } });
    await liveOpen(liveRow('chat-list', peer));
    await appApi.chatRead;
    if ((await appBindings.invoke('send_read_receipts', { peerId: peer })) !== 0) {
      throw new Error('the read receipt is still due');
    }
    liveState('open');
    if (appBindings.chatInput.disabled) {
      throw new Error('the reply left the composer disabled');
    }
    await liveSend('later text');
    liveAction('later text', 'chats.edit');
    appBindings.editInput.value = 'edited text';
    appBindings.editInput.dispatchEvent(new Event('input'));
    await appApi.editShown;
    document.getElementById('chat-edit-form').requestSubmit();
    await appApi.chatEdited;
    if (appBindings.chatComposeStatus.textContent !== appApi.strings['chats.editSent']) {
      throw new Error(`edit shows ${appBindings.chatComposeStatus.textContent}`);
    }
    await liveSend('gone text');
    liveAction('gone text', 'chats.delete');
    document.getElementById('chat-delete-confirm').click();
    await appApi.chatDeleted;
    if (appBindings.chatComposeStatus.textContent !== appApi.strings['chats.deleteSent']) {
      throw new Error(`delete shows ${appBindings.chatComposeStatus.textContent}`);
    }
  },
  // Nothing here opens Chats or asks for a pass, so the mail can only come from the runtime job.
  'catch-up': async (peer) => {
    await new Promise((resolve) => {
      const shown = appApi.mailUpdated;
      appApi.mailUpdated = (count) => {
        shown(count);
        resolve();
      };
    });
    if (!(await liveHistory(peer)).includes('edited text')) {
      throw new Error('the background pass stored no mail');
    }
  },
  'reaction-add': (peer) =>
    liveReactionSubmission(peer, 'edited text', 'reaction.add.thumbsUp', '👍'),
  'reaction-seen': (peer) => liveReactionVisible(peer, true),
  'reaction-restart-remove': (peer) =>
    liveReactionSubmission(peer, 'edited text', 'reaction.remove.thumbsUp', '👍'),
  'reaction-before-clear': (peer) => liveReactionVisible(peer, true, '❤️'),
  'reaction-removed': async (peer) => {
    await liveReactionVisible(peer, false);
    await liveReactionSubmission(peer, 'edited text', 'reaction.add.heart', '❤️');
  },
  'reaction-cleared': liveReactionCleared,
  'chat-clear': async (peer) => {
    const deleted = appApi.strings['chats.deleted'];
    await liveChats(() => liveRow('chat-list', peer)?.textContent.includes(deleted), 'the delete');
    await liveOpen(liveRow('chat-list', peer));
    const shownText = appBindings.chatMessages.textContent;
    if (
      !shownText.includes(`edited text (${appApi.strings['chats.edited']})`) ||
      !shownText.includes(deleted) ||
      shownText.includes('later text') ||
      shownText.includes('gone text')
    ) {
      throw new Error(`edit or delete did not arrive: ${shownText}`);
    }
    const replied = [...appBindings.chatMessages.querySelectorAll('.msg')].find((item) =>
      item.textContent.includes('reply text'),
    );
    if (
      replied?.querySelector('[data-delivery-state="read"]')?.getAttribute('aria-label') !==
      appApi.strings['chats.delivery.read']
    ) {
      throw new Error('the read receipt left no mark on the reply');
    }
    document.getElementById('chat-clear').click();
    if (!appBindings.clearDialog.open) {
      throw new Error('Clear asked for no confirmation');
    }
    document.getElementById('chat-clear-confirm').click();
    await appApi.chatCleared;
    liveState('open');
    if (
      appBindings.chatMessages.querySelector('.msg') ||
      document.getElementById('chat-cleared').hidden ||
      appBindings.chatInput.disabled
    ) {
      throw new Error('Clear did not empty a writable chat');
    }
    await liveSend('after clear');
  },
  'chat-block': async (peer) => {
    // Later steps sent newer texts, so the row no longer shows this one.
    await liveChats(() => liveRow('chat-list', peer), 'the chat');
    await liveOpen(liveRow('chat-list', peer));
    const { messages } = await appBindings.invoke('chat_history', { peerId: peer });
    // The peer opened these with the default setting, and this side's setting survived a restart.
    if (
      !messages.some((message) => message.text === 'after clear') ||
      messages.some((message) => message.read) ||
      !(await appBindings.invoke('privacy_settings')).sendReadReceipts
    ) {
      throw new Error('the text after Clear, default-off read receipts or the setting went wrong');
    }
    document.getElementById('chat-block').click();
    await appApi.chatBlocked;
    const status = document.getElementById('chats-status').textContent;
    if (
      !appBindings.chatDetail.hidden ||
      liveRow('chat-list', peer) ||
      !['confirmed', 'notNeeded'].some((key) => appApi.strings[`chats.blocked.${key}`] === status)
    ) {
      throw new Error(`Block left the chat: ${status}`);
    }
    await liveRefused('send_chat_text', { peerId: peer, text: 'blocked text' }, 'blocked');
    await liveRefused('chat_history', { peerId: peer }, 'blocked');
  },
  'chat-after-block': async (peer) => {
    await liveChats(() => liveRow('chat-list', peer), 'the chat');
    await liveOpen(liveRow('chat-list', peer));
    const kept = await liveHistory(peer);
    if (!kept.includes('after clear') || kept.includes('reply text')) {
      throw new Error('Clear did not survive');
    }
    await liveSend('after block', ['chats.sent', 'chats.queued']);
  },
  'chat-blocked': async (peer) => {
    await openArea('chats-area');
    await appApi.chatsDone;
    if (liveRow('chat-list', peer) || liveRow('chats-requests', peer)) {
      throw new Error('blocked peer is back in Chats');
    }
    await appBindings.invoke('unblock_peer', { peerId: peer });
    if ((await liveHistory(peer)).includes('after block')) {
      throw new Error('blocked text was stored');
    }
  },
};
const checkPeerStep = (kind, peer) =>
  (
    peerSteps[kind] ||
    smoke.uiSmokePresence.presenceSteps[kind] ||
    smoke.uiSmokePhotos.photoSteps[kind] ||
    smoke.stickerPeerChecks.steps[kind] ||
    smoke.nativeMediaCache[kind]
  )(peer);
smoke.uiSmokeChats = Object.freeze({
  checkChatProjection,
  checkEmptyRequests,
  checkFirstMessage,
  checkClearChat,
  checkChatBlock,
  checkChatEdit,
  checkChatDelete,
  checkChatDelivery,
  checkChatForwarded,
  checkChatForwardAction,
  checkChatLinkHosts,
  checkNewDevice,
  checkChatRead,
  checkPeerStep,
});
