// Scoped fixture/assertion helpers and shared smoke scenarios.
{
  const assertDeliveryMarker = (root, state) => {
    const markers = root.querySelectorAll('.delivery-marker');
    const marker = root.querySelector(`[data-delivery-state="${state}"]`);
    const meaning = appApi.strings[`chats.delivery.${state}`];
    if (
      markers.length !== 1 ||
      !marker ||
      marker.getAttribute('role') !== 'img' ||
      marker.getAttribute('aria-label') !== meaning ||
      marker.title !== meaning ||
      marker.tabIndex !== 0 ||
      marker.querySelector('svg')?.getAttribute('aria-hidden') !== 'true' ||
      (state === 'pending' && !marker.querySelector('circle')) ||
      (state === 'deviceReceived' && !marker.querySelector('rect')) ||
      (state === 'read' && marker.querySelectorAll('path').length !== 2) ||
      (state === 'nodeAccepted' && marker.querySelectorAll('path').length !== 1)
    ) {
      throw new Error(`delivery marker is wrong or inaccessible: ${state}`);
    }
  };
  const checkMessageMenuChrome = () => {
    const item = appBindings.chatMessages.querySelector('.msg');
    const more = item.querySelector('.message-more');
    const menu = item.querySelector('[role="menu"]');
    const key = (target, value) =>
      target.dispatchEvent(
        new KeyboardEvent('keydown', { key: value, bubbles: true, cancelable: true }),
      );
    if (
      item.querySelector(':scope > button') ||
      !menu.hidden ||
      more.getAttribute('aria-haspopup') !== 'menu' ||
      more.getAttribute('aria-expanded') !== 'false' ||
      more.getAttribute('aria-controls') !== menu.id
    ) {
      throw new Error('Message actions retained an always-visible toolbar');
    }
    more.click();
    if (menu.hidden || document.activeElement !== menu.querySelector('[role="menuitem"]')) {
      throw new Error('More did not open and focus its message menu');
    }
    key(document.activeElement, 'ArrowDown');
    if (document.activeElement !== menu.querySelectorAll('[role="menuitem"]')[1]) {
      throw new Error('Message menu ArrowDown did not move focus');
    }
    key(document.activeElement, 'Escape');
    if (!menu.hidden || document.activeElement !== more) {
      throw new Error('Message menu Escape did not restore More focus');
    }
    more.click();
    document.body.click();
    if (!menu.hidden) throw new Error('Outside click retained the message menu');
    const selection = window.getSelection();
    const range = document.createRange();
    range.selectNodeContents(item);
    selection.removeAllRanges();
    selection.addRange(range);
    item.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    if (!menu.hidden) throw new Error('Selected text lost its native context menu');
    selection.removeAllRanges();
    item.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    if (menu.hidden) throw new Error('Right-click did not open the message menu');
    document.dispatchEvent(Object.assign(new Event('dyapp:area-change'), { detail: 'chats-area' }));
    if (!menu.hidden) throw new Error('Area change retained the message menu');
  };
  const assertChatEditEditDeleteVisibleOutsideOwnLiveText = (editButtons) => {
    if (
      editButtons.length !== 4 ||
      editButtons[0].textContent !== appApi.strings['chats.edit'] ||
      editButtons[1].textContent !== appApi.strings['chats.delete'] ||
      editButtons[2].textContent !== appApi.strings['chats.forward'] ||
      editButtons[3].textContent !== appApi.strings['chats.forward'] ||
      [...editButtons].some((button) => !button.closest('[role="menu"]'))
    ) {
      throw new Error('Message actions are outside menus or have the wrong policy');
    }
  };
  const assertChatEditEditDidNotRefreshCurrentTextAnd = (editedArgs, peer, groupId, own) => {
    if (
      !editedArgs ||
      editedArgs.peerId !== peer ||
      editedArgs.text !== 'replacement' ||
      JSON.stringify(editedArgs.groupId) !== JSON.stringify(groupId) ||
      JSON.stringify(editedArgs.messageId) !== JSON.stringify(own.id) ||
      appBindings.editDialog.open ||
      !appBindings.chatMessages.textContent.includes(appApi.strings['chats.edited']) ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.editSent']
    ) {
      throw new Error('Edit did not refresh current text and marker');
    }
  };
  const assertChatEditUnstagedEditLostItsDraft = () => {
    if (
      !appBindings.editDialog.open ||
      appBindings.editInput.value !== 'keep draft' ||
      appBindings.editError.textContent !== appApi.strings['chats.editFailed']
    ) {
      throw new Error('unstaged Edit lost its draft');
    }
  };
  const assertChatEditStagedEditOfferedADuplicateRetry = () => {
    if (
      appBindings.editDialog.open ||
      !appBindings.chatMessages.textContent.includes('queued text') ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.editQueued']
    ) {
      throw new Error('staged Edit offered a duplicate retry');
    }
  };
  const chatEditFixture = () => {
    const fixture = {};
    const peer = 'f'.repeat(64);
    const groupId = [8, 9];
    const own = {
      author: appBindings.current.peerId,
      groupId,
      id: [1],
      text: 'original',
      deleted: false,
      edited: false,
      sentAtMs: null,
    };
    const theirs = { ...own, author: peer, id: [2], text: 'theirs' };
    const deleted = { ...own, id: [3], text: null, deleted: true };
    fixture.messages = [own, theirs, deleted];
    const row = {
      peerId: peer,
      state: 'open',
      lastMessage: own,
      preview: { body: { kind: 'text', text: own.text }, forwarded: false, sentAtMs: own.sentAtMs },
      unreadCount: 0,
    };
    const call = (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: fixture.messages });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve([row]);
      throw new Error(`unexpected Edit command: ${command}`);
    };
    return Object.assign(fixture, { peer, groupId, own, theirs, deleted, row, call });
  };
  const checkChatEditStale = async (call) => {
    appBindings.chatMessages.querySelector('[role="menuitem"]').click();
    appBindings.editInput.value = 'late';
    appBindings.editInput.dispatchEvent(new Event('input'));
    await appApi.editShown;
    const finishEditCall = smoke.pendingSmokeCall();
    const oldEdit = appBindings.editChatText((command) =>
      command === 'edit_chat_text' ? finishEditCall.call() : call(command),
    );
    const readyState = appBindings.current;
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    finishEditCall.resolve({ id: [6], queued: null });
    await oldEdit;
    if (appBindings.editDialog.open || !appBindings.chatDetail.hidden)
      throw new Error('old Edit painted new identity');
  };
  const checkChatEdit = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const fixture = chatEditFixture();
    const { peer, groupId, own, theirs, deleted, call } = fixture;
    await appBindings.openChat(peer, call);
    checkMessageMenuChrome();
    const editButtons = appBindings.chatMessages.querySelectorAll('[role="menuitem"]');
    assertChatEditEditDeleteVisibleOutsideOwnLiveText(editButtons);
    editButtons[0].click();
    if (
      !appBindings.editDialog.open ||
      appBindings.editInput.value !== 'original' ||
      !appBindings.editSave.disabled
    ) {
      throw new Error('Edit dialog did not load current own text');
    }
    appBindings.editCancel.click();
    if (appBindings.editDialog.open) throw new Error('Edit cancel left dialog open');
    editButtons[0].click();
    appBindings.editInput.value = 'replacement';
    appBindings.editInput.dispatchEvent(new Event('input'));
    await appApi.editShown;
    let editedArgs;
    fixture.messages = [{ ...own, text: 'replacement', edited: true }, theirs, deleted];
    await appBindings.editChatText((command, args) => {
      if (command === 'edit_chat_text') {
        editedArgs = args;
        return Promise.resolve({ id: [5], queued: null });
      }
      return call(command);
    });
    assertChatEditEditDidNotRefreshCurrentTextAnd(editedArgs, peer, groupId, own);
    appBindings.chatMessages.querySelector('[role="menuitem"]').click();
    appBindings.editInput.value = 'keep draft';
    appBindings.editInput.dispatchEvent(new Event('input'));
    await appApi.editShown;
    // Another operation can independently leave identical text in history.
    fixture.messages = [{ ...own, text: 'keep draft', edited: true }, theirs, deleted];
    await appBindings.editChatText((command) =>
      command === 'edit_chat_text' ? Promise.reject('diskFailed') : call(command),
    );
    assertChatEditUnstagedEditLostItsDraft();
    appBindings.editInput.value = 'queued text';
    appBindings.editInput.dispatchEvent(new Event('input'));
    await appApi.editShown;
    await appBindings.editChatText((command) => {
      if (command === 'edit_chat_text') {
        fixture.messages = [{ ...own, text: 'queued text', edited: true }, theirs, deleted];
        return Promise.resolve({ id: [6], queued: 'nodeFailed' });
      }
      return call(command);
    });
    assertChatEditStagedEditOfferedADuplicateRetry();
    await checkChatEditStale(call);
  };
  const assertChatDeleteBestEffortDeleteWarningMissing = () => {
    if (
      !appBindings.deleteDialog.open ||
      !appBindings.deleteDialog.textContent.includes(appApi.strings['chats.deleteWarning'])
    ) {
      throw new Error('best-effort Delete warning missing');
    }
  };
  const assertChatDeleteDeleteDidNotShowTerminalPlaceholder = (
    deletedArgs,
    peer,
    own,
    deleteButton,
  ) => {
    if (
      !deletedArgs ||
      deletedArgs.peerId !== peer ||
      JSON.stringify(deletedArgs.groupId) !== JSON.stringify(own.groupId) ||
      JSON.stringify(deletedArgs.messageId) !== JSON.stringify(own.id) ||
      appBindings.deleteDialog.open ||
      appBindings.chatMessages.textContent.includes('remove me') ||
      !appBindings.chatMessages.textContent.includes(appApi.strings['chats.deleted']) ||
      deleteButton() ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.deleteSent']
    ) {
      throw new Error('Delete did not show terminal placeholder');
    }
  };
  const assertChatDeleteUnstagedDeleteHidOwnText = () => {
    if (
      !appBindings.deleteDialog.open ||
      appBindings.deleteError.textContent !== appApi.strings['chats.deleteFailed'] ||
      !appBindings.chatMessages.textContent.includes('second')
    ) {
      throw new Error('unstaged Delete hid own text');
    }
  };
  const assertChatDeleteStagedDeleteWasReportedAsFailure = () => {
    if (
      appBindings.deleteDialog.open ||
      appBindings.chatMessages.textContent.includes('second') ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.deleteQueued']
    ) {
      throw new Error('staged Delete was reported as failure');
    }
  };
  const chatDeleteFixture = () => {
    const fixture = {};
    const peer = '9'.repeat(64);
    const own = {
      author: appBindings.current.peerId,
      groupId: [6],
      id: [7],
      text: 'remove me',
      edited: false,
      deleted: false,
      sentAtMs: null,
    };
    const theirs = { ...own, author: peer, id: [8], text: 'keep theirs' };
    fixture.messages = [own, theirs];
    const row = {
      peerId: peer,
      state: 'open',
      lastMessage: own,
      preview: { body: { kind: 'text', text: own.text }, forwarded: false, sentAtMs: own.sentAtMs },
      unreadCount: 0,
    };
    const call = (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: fixture.messages });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve([row]);
      throw new Error(`unexpected Delete command: ${command}`);
    };
    return Object.assign(fixture, { peer, own, theirs, row, call });
  };
  const checkChatDeleteStale = async (fixture, peer, own, theirs, call, deleteButton) => {
    fixture.messages = [{ ...own, id: [11], text: 'late' }, theirs];
    await appBindings.openChat(peer, call);
    deleteButton().click();
    const finishDeleteCall = smoke.pendingSmokeCall();
    const oldDelete = appBindings.deleteChatText((command) =>
      command === 'delete_chat_text' ? finishDeleteCall.call() : call(command),
    );
    const readyState = appBindings.current;
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    finishDeleteCall.resolve({ id: [12], queued: null });
    await oldDelete;
    if (appBindings.deleteDialog.open || !appBindings.chatDetail.hidden)
      throw new Error('old Delete painted new identity');
  };
  const checkChatDelete = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const fixture = chatDeleteFixture();
    const { peer, own, theirs, call } = fixture;
    await appBindings.openChat(peer, call);
    const deleteButton = () =>
      Array.from(appBindings.chatMessages.querySelectorAll('button')).find(
        (button) => button.textContent === appApi.strings['chats.delete'],
      );
    if (
      !deleteButton() ||
      appBindings.chatMessages.querySelectorAll('[role="menuitem"]').length !== 4
    ) {
      throw new Error('Delete action visible for peer text or Forward missing');
    }
    deleteButton().click();
    assertChatDeleteBestEffortDeleteWarningMissing();
    appBindings.deleteCancel.click();
    if (
      appBindings.deleteDialog.open ||
      !appBindings.chatMessages.textContent.includes('remove me')
    ) {
      throw new Error('Cancel deleted own text');
    }
    deleteButton().click();
    let deletedArgs;
    await appBindings.deleteChatText((command, args) => {
      if (command === 'delete_chat_text') {
        deletedArgs = args;
        fixture.messages = [{ ...own, text: null, deleted: true }, theirs];
        return Promise.resolve({ id: [9], queued: null });
      }
      return call(command);
    });
    assertChatDeleteDeleteDidNotShowTerminalPlaceholder(deletedArgs, peer, own, deleteButton);
    fixture.messages = [{ ...own, id: [10], text: 'second' }, theirs];
    await appBindings.openChat(peer, call);
    deleteButton().click();
    // A concurrent tombstone cannot acknowledge this refused operation.
    fixture.messages = [{ ...fixture.messages[0], text: null, deleted: true }, theirs];
    await appBindings.deleteChatText((command) =>
      command === 'delete_chat_text' ? Promise.reject('diskFailed') : call(command),
    );
    assertChatDeleteUnstagedDeleteHidOwnText();
    fixture.messages = [{ ...own, id: [10], text: 'second' }, theirs];
    await appBindings.deleteChatText((command) => {
      if (command === 'delete_chat_text') {
        fixture.messages = [{ ...fixture.messages[0], text: null, deleted: true }, theirs];
        return Promise.resolve({ id: [11], queued: 'nodeFailed' });
      }
      return call(command);
    });
    assertChatDeleteStagedDeleteWasReportedAsFailure();
    await checkChatDeleteStale(fixture, peer, own, theirs, call, deleteButton);
  };
  const readNewDeviceFixture = (fixture) => {
    if (fixture.stop) {
      fixture.stop.reached();
      return fixture.stop.answered;
    }
    return fixture.raised === null
      ? Promise.reject(new Error('locked'))
      : Promise.resolve(fixture.raised);
  };
  const newDeviceFixture = () => {
    const fixture = {};
    const peer = '9'.repeat(64);
    const notice = document.getElementById('chat-new-device-notice');
    const status = document.getElementById('chats-status');
    fixture.raised = true;
    fixture.stop = null;
    fixture.acknowledge = () => Promise.reject(new Error('busy'));
    const call = (command) => {
      if (command === 'chat_history') return Promise.resolve({ state: 'open', messages: [] });
      if (command === 'contact_new_device') return readNewDeviceFixture(fixture);
      if (command === 'acknowledge_new_device') return fixture.acknowledge();
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve([]);
      throw new Error(`unexpected new-device command: ${command}`);
    };
    return Object.assign(fixture, { peer, notice, status, call });
  };
  const checkNewDeviceStale = async (fixture) => {
    const { peer, notice, call } = fixture;
    const departures = [
      () => document.getElementById('chat-back').click(),
      () => {
        appBindings.identityGeneration += 1;
      },
    ];
    for (const leave of departures) {
      const held = {};
      held.asked = new Promise((resolve) => {
        held.reached = resolve;
      });
      held.answered = new Promise((resolve) => {
        held.answer = resolve;
      });
      fixture.stop = held;
      const opening = appBindings.openChat(peer, call);
      await held.asked;
      leave();
      held.answer(true);
      await opening;
      if (!notice.hidden) throw new Error('a stale answer raised the new-device notice');
    }
    fixture.stop = null;
    document.getElementById('chat-back').click();
  };
  const checkNewDeviceAckCase = async (fixture, departure, outcome) => {
    const { peer, notice, call } = fixture;
    const button = document.getElementById('chat-new-device-ack');
    const focus = document.getElementById('chat-back');
    fixture.raised = true;
    await appBindings.openChat(peer, call);
    const oldGate = smoke.pendingSmokeCall();
    let calls = 0;
    fixture.acknowledge = () => {
      calls += 1;
      return oldGate.call();
    };
    const old = appBindings.acknowledgeDevice(call);
    const duplicate = appBindings.acknowledgeDevice(call);
    if (calls !== 1) throw Error('duplicate device acknowledgement was admitted');
    await duplicate;
    if (departure === 'identity') appBindings.identityGeneration += 1;
    const currentPeer = departure === 'peer' ? '8'.repeat(64) : peer;
    await appBindings.openChat(currentPeer, call);
    if (button.disabled) throw Error('new acknowledgement view retained an old busy state');
    const currentGate = smoke.pendingSmokeCall();
    fixture.acknowledge = currentGate.call;
    focus.focus();
    const current = appBindings.acknowledgeDevice(call);
    oldGate[outcome](new Error('old acknowledgement failure'));
    await old;
    if (!button.disabled || notice.hidden || document.activeElement !== focus)
      throw Error('old device acknowledgement changed the current pending view');
    if (outcome === 'resolve') fixture.raised = false;
    currentGate[outcome](new Error('current acknowledgement failure'));
    await current;
    if (button.disabled || notice.hidden !== (outcome === 'resolve'))
      throw Error('current device acknowledgement did not settle its own view');
  };
  const checkNewDeviceAckOwnership = async (fixture) => {
    for (const departure of ['identity', 'peer', 'same-peer']) {
      for (const outcome of ['resolve', 'reject'])
        await checkNewDeviceAckCase(fixture, departure, outcome);
    }
  };
  const checkNewDevice = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const fixture = newDeviceFixture();
    const { peer, notice, status, call } = fixture;
    await appBindings.openChat(peer, call);
    if (notice.hidden) throw new Error('a raised new-device notice stayed hidden');
    await smoke.shot('chat-new-device');
    for (const flag of [true, null]) {
      fixture.raised = flag;
      await appApi.mailUpdated(0, call);
      if (notice.hidden) throw new Error('a mail pass hid the new-device notice');
    }
    fixture.raised = true;
    await appBindings.acknowledgeDevice(call);
    if (notice.hidden || !status.textContent.includes(appApi.strings['chats.newDevice.failed'])) {
      throw new Error('a failed acknowledgement dismissed the notice silently');
    }
    fixture.acknowledge = () => {
      fixture.raised = false;
      return Promise.resolve();
    };
    await appBindings.acknowledgeDevice(call);
    if (!notice.hidden || document.activeElement !== appBindings.chatInput) {
      throw new Error('the acknowledgement left the notice or lost focus');
    }
    fixture.raised = true;
    await appBindings.openChat(peer, call);
    if (notice.hidden) throw new Error('reopening lost a raised notice');
    document.getElementById('chat-back').click();
    if (!notice.hidden) throw new Error('leaving the chat kept the notice');
    // An answer for a chat left behind, or for an earlier identity, shows nothing.
    await checkNewDeviceAckOwnership(fixture);
    await checkNewDeviceStale(fixture);
  };
  const assertChatDeliveryPendingOwnMessageOrPeerDeliveryStatus = () => {
    assertDeliveryMarker(appBindings.chatMessages, 'pending');
  };
  const assertChatDeliveryNodeAcceptanceDidNotRefreshAnOpen = () => {
    assertDeliveryMarker(appBindings.chatMessages, 'nodeAccepted');
  };
  const assertChatDeliveryDeviceReceiptStatusDidNotSurviveReopening = () => {
    assertDeliveryMarker(appBindings.chatMessages, 'deviceReceived');
  };
  const assertChatDeliveryAFailedPassHidTheCommittedMessage = () => {
    if (
      document.querySelectorAll('#chat-list button').length !== 1 ||
      !appBindings.chatList.textContent.includes('incoming')
    ) {
      throw new Error('a failed pass hid the committed message');
    }
  };
  const checkChatDelivery = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const peer = '8'.repeat(64);
    const own = {
      author: appBindings.current.peerId,
      groupId: [1],
      id: [1],
      text: 'outgoing',
      edited: false,
      deleted: false,
      sentAtMs: null,
    };
    const theirs = { ...own, author: peer, id: [2], text: 'incoming', delivery: 'nodeAccepted' };
    let delivery = 'pending';
    const call = (command) => {
      if (command === 'receive_mail') return Promise.resolve(0);
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [{ ...own, delivery }, theirs] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve([]);
      throw new Error(`unexpected delivery command: ${command}`);
    };
    await appBindings.openChat(peer, call);
    assertChatDeliveryPendingOwnMessageOrPeerDeliveryStatus();
    delivery = 'nodeAccepted';
    await appApi.mailUpdated(0, call);
    assertChatDeliveryNodeAcceptanceDidNotRefreshAnOpen();
    delivery = 'deviceReceived';
    document.getElementById('chat-back').click();
    await appBindings.openChat(peer, call);
    assertChatDeliveryDeviceReceiptStatusDidNotSurviveReopening();
    document.getElementById('chat-back').click();
    // A lost ACK fails the pass after the commit; the committed row still appears, once.
    const committed = [
      {
        peerId: peer,
        state: 'open',
        lastMessage: theirs,
        preview: {
          body: { kind: 'text', text: theirs.text },
          forwarded: false,
          sentAtMs: theirs.sentAtMs,
        },
        unreadCount: 1,
      },
    ];
    await appApi.mailUpdated(null, (command) => {
      if (command === 'chat_rows') return Promise.resolve(committed);
      throw new Error(`unexpected refresh command: ${command}`);
    });
    assertChatDeliveryAFailedPassHidTheCommittedMessage();
  };
  const assertChatForwardedForwardedHistoryMarkerOrVerifiedMLSSender = (messages, peer) => {
    if (
      messages.length !== 2 ||
      !messages[0].textContent.includes(appApi.strings['chats.forwarded']) ||
      messages[1].textContent.includes(appApi.strings['chats.forwarded']) ||
      !messages[0].textContent.startsWith(appBindings.shortPeerId(peer))
    ) {
      throw new Error('forwarded history marker or verified MLS sender was lost');
    }
  };
  const checkChatForwarded = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const peer = '7'.repeat(64);
    const forwarded = {
      author: peer,
      groupId: [1],
      id: [1],
      text: 'shared words',
      forwarded: true,
      edited: false,
      deleted: false,
      sentAtMs: null,
    };
    const ordinary = { ...forwarded, id: [2], text: 'own words', forwarded: false };
    appBindings.renderChatRows([
      {
        peerId: peer,
        state: 'open',
        lastMessage: forwarded,
        preview: { body: { kind: 'text', text: forwarded.text }, forwarded: true, sentAtMs: null },
        unreadCount: 0,
      },
    ]);
    const preview = document.querySelector('#chat-list button .caption');
    if (!preview?.textContent.startsWith(`${appApi.strings['chats.forwarded']} · shared words`)) {
      throw new Error('forwarded label missing from chat list preview');
    }
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'open', messages: [forwarded, ordinary] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve([]);
      throw new Error(`unexpected forwarded command: ${command}`);
    });
    const messages = appBindings.chatMessages.querySelectorAll('p');
    assertChatForwardedForwardedHistoryMarkerOrVerifiedMLSSender(messages, peer);
    document.getElementById('chat-back').click();
  };
  const assertChatForwardActionForwardPickerIncludedARequestOrSource = (targetPeer) => {
    if (
      !appBindings.forwardDialog.open ||
      appBindings.forwardSelect.options.length !== 1 ||
      appBindings.forwardSelect.value !== targetPeer
    )
      throw new Error('Forward picker included a request or source');
  };
  const assertChatForwardActionForwardActionDidNotSendTheSelected = (
    sentArgs,
    sourcePeer,
    source,
    targetPeer,
  ) => {
    if (
      !sentArgs ||
      sentArgs.sourcePeerId !== sourcePeer ||
      sentArgs.sourceAuthor !== sourcePeer ||
      JSON.stringify(sentArgs.sourceGroupId) !== JSON.stringify(source.groupId) ||
      JSON.stringify(sentArgs.sourceMessageId) !== JSON.stringify(source.id) ||
      sentArgs.targetPeerId !== targetPeer ||
      appBindings.forwardDialog.open ||
      appBindings.activeChat?.peerId !== targetPeer ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.forwardSent']
    ) {
      throw new Error('Forward action did not send the selected source to the open target');
    }
  };
  const assertChatForwardActionStagedForwardWasReportedAsUnstagedFailure = (targetPeer) => {
    if (
      appBindings.forwardDialog.open ||
      appBindings.activeChat?.peerId !== targetPeer ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.forwardQueued']
    ) {
      throw new Error('staged Forward was reported as unstaged failure');
    }
  };
  const assertChatForwardActionForwardPickerDidNotRejectAnAbsent = () => {
    if (
      !appBindings.forwardDialog.open ||
      !appBindings.forwardConfirm.disabled ||
      !appBindings.forwardError.textContent.includes(appApi.strings['chats.forwardNoTargets'])
    ) {
      throw new Error('Forward picker did not reject an absent target');
    }
  };
  // Refusals reject; committed forwards resolve with their ID and any queued delivery error.
  const stageForwardFixture = (fixture, source, args) => {
    fixture.sentArgs = args;
    fixture.sentCount += 1;
    if (fixture.sendError === 'diskFailed') return Promise.reject(fixture.sendError);
    fixture.targetMessages = [
      {
        ...source,
        text: fixture.sentText ?? source.text,
        author: appBindings.current.peerId,
        groupId: [8],
        id: [9],
        forwarded: true,
        delivery: 'pending',
      },
    ];
    return Promise.resolve({ id: [9], queued: fixture.sendError });
  };
  const chatForwardFixture = () => {
    const fixture = {};
    const sourcePeer = '4'.repeat(64);
    const targetPeer = '5'.repeat(64);
    const requestPeer = '6'.repeat(64);
    const source = {
      author: sourcePeer,
      groupId: [3],
      id: [7],
      text: 'share this',
      forwarded: false,
      deleted: false,
      edited: false,
      sentAtMs: null,
    };
    const rows = [
      {
        peerId: sourcePeer,
        state: 'open',
        lastMessage: source,
        preview: { body: { kind: 'text', text: source.text }, forwarded: false, sentAtMs: null },
        unreadCount: 0,
      },
      {
        peerId: targetPeer,
        state: 'open',
        lastMessage: null,
        preview: { body: { kind: 'empty' }, forwarded: false, sentAtMs: null },
        unreadCount: 0,
      },
      {
        peerId: requestPeer,
        state: 'requestReceived',
        lastMessage: null,
        preview: { body: { kind: 'empty' }, forwarded: false, sentAtMs: null },
        unreadCount: 0,
      },
    ];
    fixture.targetMessages = [];
    fixture.sendError = null;
    fixture.sentArgs = undefined;
    fixture.sentCount = 0;
    fixture.sentText = null;
    const call = (command, args) => {
      if (command === 'chat_history')
        return Promise.resolve({
          state: 'open',
          messages: args.peerId === sourcePeer ? [source] : fixture.targetMessages,
        });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve(rows);
      if (command === 'forward_chat_text') return stageForwardFixture(fixture, source, args);
      throw new Error(`unexpected Forward command: ${command}`);
    };
    appBindings.renderChatRows(rows);
    return Object.assign(fixture, { sourcePeer, targetPeer, source, rows, call });
  };
  const checkChatForwardStale = async (sourcePeer, rows, call, forwardButton) => {
    appBindings.renderChatRows(rows);
    await appBindings.openChat(sourcePeer, call);
    forwardButton().click();
    let finishForward;
    const commandStartedCall = smoke.pendingSmokeCall();
    const started = commandStartedCall.call();
    const late = appBindings.forwardChatText((command, args) =>
      command === 'forward_chat_text'
        ? new Promise((resolve) => {
            finishForward = resolve;
            commandStartedCall.resolve();
          })
        : call(command, args),
    );
    await started;
    const readyState = appBindings.current;
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    finishForward({ id: [10], queued: null });
    await late;
    if (appBindings.forwardDialog.open || !appBindings.chatDetail.hidden)
      throw new Error('old Forward painted new identity');
  };
  const checkChatForwardQueued = async (fixture, forwardButton) => {
    // The core forwards the current text, so the UI must not match the selected text to find it.
    fixture.targetMessages = [];
    fixture.sendError = 'nodeFailed';
    fixture.sentText = 'edited after selection';
    forwardButton().click();
    const sentBefore = fixture.sentCount;
    await appBindings.forwardChatText(fixture.call);
    await appBindings.forwardChatText(fixture.call);
    if (fixture.sentCount !== sentBefore + 1)
      throw new Error('queued Forward allowed a fresh resubmission');
    fixture.sentText = null;
    assertChatForwardActionStagedForwardWasReportedAsUnstagedFailure(fixture.targetPeer);
  };
  const checkChatForwardAction = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const fixture = chatForwardFixture();
    const { sourcePeer, targetPeer, source, rows, call } = fixture;
    await appBindings.openChat(sourcePeer, call);
    const forwardButton = () =>
      Array.from(appBindings.chatMessages.querySelectorAll('button')).find(
        (button) => button.textContent === appApi.strings['chats.forward'],
      );
    forwardButton().click();
    assertChatForwardActionForwardPickerIncludedARequestOrSource(targetPeer);
    appBindings.forwardCancel.click();
    if (appBindings.forwardDialog.open || fixture.sentArgs)
      throw new Error('Forward cancel staged a message');
    forwardButton().click();
    fixture.sendError = 'diskFailed';
    await appBindings.forwardChatText(call);
    if (
      !appBindings.forwardDialog.open ||
      appBindings.forwardError.textContent !== appApi.strings['chats.forwardFailed']
    ) {
      throw new Error('unstaged Forward closed the target picker');
    }
    fixture.sendError = null;
    await appBindings.forwardChatText(call);
    assertChatForwardActionForwardActionDidNotSendTheSelected(
      fixture.sentArgs,
      sourcePeer,
      source,
      targetPeer,
    );
    await appBindings.openChat(sourcePeer, call);
    await checkChatForwardQueued(fixture, forwardButton);
    await appBindings.openChat(sourcePeer, call);
    appBindings.renderChatRows([rows[0]]);
    forwardButton().click();
    assertChatForwardActionForwardPickerDidNotRejectAnAbsent();
    document.getElementById('chat-back').click();
    if (appBindings.forwardDialog.open) throw new Error('Forward dialog survived chat navigation');
    await checkChatForwardStale(sourcePeer, rows, call, forwardButton);
  };
  const assertChatLinkHostsIDNOrUserinfoLinkHostWasMisidentified = (hosts) => {
    if (hosts.length !== 2 || hosts[0] !== 'xn--bcher-kva.example' || hosts[1] !== 'evil.example') {
      throw new Error('IDN or userinfo link host was misidentified');
    }
  };
  const assertChatLinkHostsLinkHostMissingOrLinkPreviewWas = (rendered, hosts) => {
    if (
      !rendered?.textContent.includes(`${appApi.strings['chats.linkHost']}: ${hosts.join(', ')}`) ||
      rendered.querySelector('a, img, iframe')
    ) {
      throw new Error('link host missing or link preview was created');
    }
  };
  const checkChatLinkHosts = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const peer = '3'.repeat(64);
    const text = 'See https://bücher.example/path and https://paypal.com@evil.example/login';
    // Native projection tests cover parsing; this fixture preserves that exact IPC result.
    const hosts = ['xn--bcher-kva.example', 'evil.example'];
    assertChatLinkHostsIDNOrUserinfoLinkHostWasMisidentified(hosts);
    const message = {
      author: peer,
      groupId: [1],
      id: [1],
      text,
      linkHosts: hosts,
      deleted: false,
      edited: false,
      sentAtMs: null,
    };
    await appBindings.openChat(peer, (command) => {
      if (command === 'chat_history')
        return Promise.resolve({ state: 'requestReceived', messages: [message] });
      if (command === 'mark_chat_read') return Promise.resolve(0);
      if (command === 'chat_rows') return Promise.resolve([]);
      throw new Error(`unexpected link host command: ${command}`);
    });
    const rendered = appBindings.chatMessages.querySelector('p');
    assertChatLinkHostsLinkHostMissingOrLinkPreviewWas(rendered, hosts);
    const project = (changes) =>
      appApi.chatMessage({ ...message, ...changes }, peer, { state: 'requestReceived' }, () => {
        throw new Error('Link metadata unexpectedly invoked IPC');
      });
    assertChatLinkHostsLinkHostMissingOrLinkPreviewWas(
      project({ text: 'https://must-not-be-parsed.example/' }),
      hosts,
    );
    for (const hidden of [{ deleted: true }, { linkHosts: [] }]) {
      if (project(hidden).textContent.includes(`${appApi.strings['chats.linkHost']}:`)) {
        throw new Error('Deleted or unprojected text displayed link hosts');
      }
    }
    document.getElementById('chat-back').click();
  };
  const assertChatReadReadMarkIsNotOnTheCovered = (seen, later) => {
    assertDeliveryMarker(seen, 'read');
    assertDeliveryMarker(later, 'nodeAccepted');
  };
  const checkChatRead = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const peer = '5'.repeat(64);
    const own = {
      author: appBindings.current.peerId,
      groupId: [1],
      text: 'seen',
      deleted: false,
      edited: false,
      delivery: 'nodeAccepted',
      sentAtMs: null,
    };
    const messages = [
      { ...own, id: [1], read: true },
      { ...own, id: [2], text: 'later', read: false },
    ];
    const sent = [];
    const call = (command) => {
      sent.push(command);
      if (command === 'chat_history') return Promise.resolve({ state: 'open', messages });
      return Promise.resolve(command === 'chat_rows' ? [] : 0);
    };
    Object.defineProperty(document, 'hidden', { configurable: true, value: true });
    await appBindings.openChat(peer, call);
    const [seen, later] = appBindings.chatMessages.querySelectorAll('.msg');
    assertChatReadReadMarkIsNotOnTheCovered(seen, later);
    for (const changes of [{ edited: true }, { deleted: true }]) {
      const row = appApi.chatMessage(
        { ...own, id: [3], read: true, ...changes },
        peer,
        { state: 'open' },
        call,
      );
      if (row.querySelector('[data-delivery-state="read"]')) {
        throw new Error('edited or deleted text claimed a read state');
      }
    }
    if (sent.includes('mark_chat_read') || sent.includes('send_read_receipts')) {
      throw new Error('a hidden window counted as reading');
    }
    delete document.hidden;
    const shown = appApi.mailUpdated;
    let pass;
    appApi.mailUpdated = (changed) => {
      pass = shown(changed, call);
    };
    document.dispatchEvent(new Event('visibilitychange'));
    appApi.mailUpdated = shown;
    await pass;
    await appApi.chatRead;
    if (!sent.includes('mark_chat_read') || !sent.includes('send_read_receipts')) {
      throw new Error('returning to the window did not read the chat');
    }
    document.getElementById('chat-back').click();
  };
  const chatGroupingFixture = () => {
    const peer = '7'.repeat(64);
    const own = appBindings.current.peerId;
    const base = new Date(2026, 0, 15, 12, 0).getTime();
    const entry = (a, i, t, s) => ({ author: a, groupId: [1], id: [i], text: t, sentAtMs: s });
    const messages = [
      entry(own, 1, 'one', base),
      entry(own, 2, 'two', base + 14 * 60000),
      entry(own, 3, 'three', base + 16 * 60000),
      entry(peer, 4, 'four', base + 17 * 60000),
      entry(peer, 5, 'five', base + 18 * 60000),
      entry(own, 6, 'six', new Date(2026, 0, 16, 0, 1).getTime()),
      entry(own, 7, 'pending', null),
    ];
    const call = (command) => {
      if (command === 'chat_history') return Promise.resolve({ state: 'open', messages });
      return Promise.resolve(command === 'chat_rows' ? [] : 0);
    };
    return { peer, call };
  };
  const checkChatGrouping = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const { peer, call } = chatGroupingFixture();
    await appBindings.openChat(peer, call);
    const groups = appBindings.chatMessages.querySelectorAll('.message-group');
    const days = appBindings.chatMessages.querySelectorAll('time.day');
    if (
      groups.length !== 5 ||
      days.length !== 2 ||
      groups[0].querySelectorAll('.msg').length !== 2 ||
      groups[1].querySelectorAll('.msg').length !== 1 ||
      groups[2].querySelectorAll('.msg').length !== 2 ||
      groups[2].querySelectorAll('b').length !== 1 ||
      groups[0].querySelector('b') ||
      groups[1].querySelector('b') ||
      groups[4].querySelector('time')
    ) {
      throw new Error('15-minute/day grouping or author projection is wrong');
    }
    const times = appBindings.chatMessages.querySelectorAll('.msg time');
    if (
      times.length !== 6 ||
      [...times].some(
        (time) => !time.dateTime.includes('2026-') || time.textContent.includes('2026'),
      )
    ) {
      throw new Error('Compact time lost its exact accessible timestamp');
    }
    const first = groups[0].querySelector('.msg');
    first.querySelector('.message-more').click();
    [...first.querySelectorAll('[role="menuitem"]')]
      .find((button) => button.textContent === appApi.strings['chats.edit'])
      .click();
    if (appBindings.editInput.value !== 'one') throw new Error('Grouping changed the Edit target');
    appBindings.editCancel.click();
    document.getElementById('chat-back').click();
  };
  smoke.uiSmokeChatMessages = Object.freeze({
    checkChatGrouping,
    checkChatEdit,
    checkChatDelete,
    checkNewDevice,
    checkChatDelivery,
    checkChatForwarded,
    checkChatForwardAction,
    checkChatLinkHosts,
    checkChatRead,
  });
}
