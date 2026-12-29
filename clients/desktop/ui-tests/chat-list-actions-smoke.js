// First-message and block scenarios; shared assertions stay in chat-list-smoke.js.
{
  const sendFirstText = async (found) => {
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
      if (command === 'chat_history') {
        return Promise.resolve({ state: 'requestSent', messages: [own] });
      }
      if (command === 'mark_chat_read') {
        return Promise.resolve(0);
      }
      if (command === 'chat_rows') {
        return Promise.resolve([
          {
            peerId: found.peerId,
            state: 'requestSent',
            lastMessage: own,
            preview: { body: { kind: 'text', text: own.text }, forwarded: false, sentAtMs: null },
            unreadCount: 0,
          },
        ]);
      }
      throw new Error(`unexpected first text command: ${command}`);
    });
    smoke.firstMessageAssertions.pending(sent, found);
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
    if (messageButton.disabled) {
      throw new Error('Found profile cannot start a message');
    }
    messageButton.click();
    await appApi.chatOpened;
    smoke.firstMessageAssertions.detail(found);
    appBindings.chatInput.value = 'first text';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    await appApi.composerShown;
    await sendFirstText(found);
    let second = 0;
    await appApi.composerShown;
    await appBindings.sendChatText(() => {
      second += 1;
      throw new Error('second request sent');
    });
    if (second) {
      throw new Error('second unanswered text was sent');
    }
    appBindings.showArea('search-area');
    appBindings.closeFound();
  };
  const checkBlockCompletion = async (open) => {
    await appBindings.blockChat((command) => {
      if (command === 'block_peer') {
        return Promise.resolve({ revocation: 'pending', detail: 'offline' });
      }
      if (command === 'chat_rows') {
        return Promise.resolve([]);
      }
      throw new Error(`unexpected successful block: ${command}`);
    });
    smoke.firstMessageAssertions.blockCompleted();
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
    if (!appBindings.chatDetail.hidden) {
      throw new Error('old Block repainted new identity');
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
        if (command === 'chat_history') {
          return Promise.resolve({ state, messages: [message] });
        }
        if (command === 'mark_chat_read') {
          return Promise.resolve(0);
        }
        if (command === 'chat_rows') {
          return Promise.resolve([row]);
        }
        throw new Error(`unexpected block setup: ${command}`);
      });
    appBindings.renderChatRows([row]);
    await open('requestReceived');
    smoke.firstMessageAssertions.blockRequest();
    await appBindings.blockChat((command) => {
      if (command === 'block_peer') {
        return Promise.reject('diskFailed');
      }
      throw new Error(`unexpected failed block: ${command}`);
    });
    smoke.firstMessageAssertions.blockFailed();
    await open('open');
    if (document.getElementById('chat-block').hidden) {
      throw new Error('open chat Block missing');
    }
    await checkBlockCompletion(open);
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
        if (command === 'chat_history') {
          return Promise.resolve(currentHistory);
        }
        if (command === 'mark_chat_read') {
          return Promise.resolve(0);
        }
        if (command === 'chat_rows') {
          return Promise.resolve([row]);
        }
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
    smoke.firstMessageAssertions.clearConfirm();
    appBindings.clearCancel.click();
    if (appBindings.clearDialog.open || !appBindings.chatMessages.textContent.includes('private')) {
      throw new Error('Cancel cleared the chat');
    }
    document.getElementById('chat-clear').click();
    await appBindings.clearChat((command) => {
      if (command === 'clear_chat') {
        return Promise.reject('diskFailed');
      }
      throw new Error(`unexpected failed clear: ${command}`);
    });
    smoke.firstMessageAssertions.clearFailed();
    let clearCalls = 0;
    await appBindings.clearChat((command) => {
      if (command === 'clear_chat') {
        clearCalls += 1;
        return Promise.resolve(1);
      }
      if (command === 'chat_history') {
        return Promise.resolve({ state: 'open', messages: [] });
      }
      if (command === 'mark_chat_read') {
        return Promise.resolve(0);
      }
      if (command === 'chat_rows') {
        return Promise.resolve([
          {
            ...row,
            lastMessage: null,
            preview: { body: { kind: 'empty' }, forwarded: false, sentAtMs: null },
          },
        ]);
      }
      throw new Error(`unexpected clear command: ${command}`);
    });
    smoke.firstMessageAssertions.clearCompleted(clearCalls);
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
  smoke.uiSmokeChatListActions = Object.freeze({
    checkFirstMessage,
    checkClearChat,
    checkChatBlock,
  });
}
