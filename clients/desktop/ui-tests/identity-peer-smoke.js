// Scoped fixture/assertion helpers and shared smoke scenarios.
{
  // A result from an old identity must not paint or unlock controls for a newer one.
  const assertStaleSearchAndChatsOldSearchChangedNewSearchState = () => {
    if (
      !appBindings.searchBusy ||
      document.getElementById('search-status').textContent !== appApi.strings['search.loading']
    ) {
      throw new Error('old search changed new search state');
    }
  };
  const assertStaleSearchAndChatsCurrentSearchDidNotFinish = () => {
    if (
      appBindings.searchBusy ||
      document.getElementById('search-status').textContent !== appApi.strings['search.empty']
    ) {
      throw new Error('current search did not finish');
    }
  };
  const assertStaleSearchAndChatsOldMailboxChangedNewChats = (oldLikedCalls) => {
    if (
      oldLikedCalls ||
      document.getElementById('chats-status').textContent !== appApi.strings['chats.loading']
    ) {
      throw new Error('old mailbox changed new Chats');
    }
  };
  const checkStaleMailbox = async (readyState) => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const finishMailCall = smoke.pendingSmokeCall();
    let oldLikedCalls = 0;
    const oldChats = appApi.showChats((command) => {
      if (command === 'liked_you') {
        oldLikedCalls += 1;
        return Promise.resolve([]);
      }
      return finishMailCall.call();
    });
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    const finishNewMailCall = smoke.pendingSmokeCall();
    const newChats = appApi.showChats((command) =>
      ['liked_you', 'chat_rows'].includes(command) ? Promise.resolve([]) : finishNewMailCall.call(),
    );
    finishMailCall.resolve(1);
    await oldChats;
    assertStaleSearchAndChatsOldMailboxChangedNewChats(oldLikedCalls);
    finishNewMailCall.resolve(0);
    await newChats;
    if (document.getElementById('chats-status').textContent !== appApi.strings['chats.none']) {
      throw new Error('current Chats did not finish');
    }
  };
  const checkStaleChatRefresh = async (readyState) => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const finishRowsCall = smoke.pendingSmokeCall();
    const oldRefresh = appApi.mailUpdated(null, () => finishRowsCall.call());
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    const shownRows = appBindings.chatList.childElementCount;
    finishRowsCall.resolve([
      {
        peerId: '6'.repeat(64),
        state: 'open',
        lastMessage: null,
        preview: { body: { kind: 'empty' }, forwarded: false, sentAtMs: null },
        unreadCount: 0,
      },
    ]);
    await oldRefresh;
    if (appBindings.chatList.childElementCount !== shownRows) {
      throw new Error('old refresh rendered Chats rows');
    }
    await appBindings.act(Promise.resolve(readyState));
  };
  const checkSearchPages = async () => {
    const more = document.getElementById('search-more-results');
    const requests = [];
    const call = searchWithoutMetadata((_command, payload) => {
      const { request, nextPage } = payload.query;
      requests.push({ request, nextPage });
      return Promise.resolve({
        profiles: [],
        offered: [],
        filters: {},
        partial: !nextPage,
        failures: [],
        hasMore: !nextPage,
      });
    });
    await appBindings.runSearch(call);
    if (more.hidden) {
      throw new Error('Empty partial page hid the continuation');
    }
    await appBindings.runSearch(call, true);
    if (
      !more.hidden ||
      requests.length !== 2 ||
      requests[0].nextPage ||
      !requests[1].nextPage ||
      requests[0].request !== requests[1].request
    ) {
      throw new Error('Search continuation did not keep its original query or stop at exhaustion');
    }
  };
  const searchWithoutMetadata = (run) => (command, payload) =>
    ['contact_names', 'place_countries'].includes(command)
      ? Promise.resolve([])
      : run(command, payload);
  const searchFixturePage = (peerId, scale) => ({
    profiles: [
      {
        peerId,
        version: 1,
        draft: {
          name: '',
          country: '',
          photos: [],
          birthYear: null,
          birthMonth: null,
          birthDay: null,
        },
      },
    ],
    offered: [scale.field],
    filters: {},
    partial: false,
    failures: [],
    hasMore: false,
  });
  const checkCancelledSearch = async () => {
    const cancel = document.getElementById('search-cancel');
    const run = document.getElementById('run-search');
    const status = document.getElementById('search-status');
    const [oldScale, newScale] = appApi.profileFields.scaleFields;
    const oldPage = searchFixturePage('6'.repeat(64), oldScale);
    const newPeer = '5'.repeat(64);
    const newPage = searchFixturePage(newPeer, newScale);
    const first = smoke.pendingSmokeCall();
    const late = appBindings.runSearch(searchWithoutMetadata(first.call));
    await smoke.waitForSignal('obsolete search invocation', first.started);
    if (cancel.closest('[hidden]') || !run.disabled) {
      throw new Error('Cancel is unavailable');
    }
    cancel.click();
    if (run.disabled || status.textContent !== appApi.strings['search.idle']) {
      throw new Error('Cancel did not reopen the search form');
    }

    const second = smoke.pendingSmokeCall();
    const current = appBindings.runSearch(searchWithoutMetadata(second.call));
    await smoke.waitForSignal('replacement search invocation', second.started);
    second.resolve(newPage);
    await smoke.waitForSignal('replacement search completion', current);
    const assertSuccessor = () => {
      const rows = document.querySelectorAll('#search-results [data-peer-id]');
      if (
        appBindings.searchBusy ||
        rows.length !== 1 ||
        rows[0].dataset.peerId !== newPeer ||
        document.getElementById(`search-${oldScale.key}`) ||
        !document.getElementById(`search-${newScale.key}`)
      ) {
        throw new Error('Expected only the replacement result and its offered filter');
      }
    };
    assertSuccessor();
    first.resolve(oldPage);
    await smoke.waitForSignal('cancelled search completion', late);
    assertSuccessor();
  };
  const checkStaleSearchAndChats = async () => {
    const readyState = appBindings.current;
    await openArea('search-area');
    const finishOldCall = smoke.pendingSmokeCall();
    const oldSearch = appBindings.runSearch(searchWithoutMetadata(finishOldCall.call));
    if (!appBindings.searchBusy) {
      throw new Error('old search did not start');
    }
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    await openArea('search-area');
    const finishCurrentCall = smoke.pendingSmokeCall();
    const newSearch = appBindings.runSearch(searchWithoutMetadata(finishCurrentCall.call));
    finishOldCall.resolve({ profiles: [], offered: [], partial: false, failures: [] });
    await oldSearch;
    assertStaleSearchAndChatsOldSearchChangedNewSearchState();
    finishCurrentCall.resolve({ profiles: [], offered: [], partial: false, failures: [] });
    await newSearch;
    assertStaleSearchAndChatsCurrentSearchDidNotFinish();

    await checkCancelledSearch();
    await checkSearchPages();
    await checkStaleMailbox(readyState);
    await checkStaleChatRefresh(readyState);
  };
  // Even reopening the same card object for a new identity cannot admit an old peer response.
  const assertStalePeerActionsOldLikeChangedNewControls = () => {
    if (
      !document.getElementById('view-like').disabled ||
      appBindings.viewStatus.textContent !== appApi.strings['view.sending']
    ) {
      throw new Error('old like changed new controls');
    }
  };
  const assertStalePeerActionsCurrentLikeDidNotFinish = () => {
    if (
      document.getElementById('view-like').disabled ||
      !document.getElementById('view-like').hidden
    ) {
      throw new Error('current like did not finish');
    }
  };
  const checkStalePeerActions = async () => {
    const readyState = appBindings.current;
    const found = {
      peerId: 'f'.repeat(64),
      draft: { birthYear: null, birthMonth: null, birthDay: null },
      place: '',
    };
    const card = appBindings.resultCard(found, 'stale-peer');
    const reopen = async () => {
      await openArea('search-area');
      appBindings.searchResults.append(card);
      appBindings.openFound(found, card, () => Promise.resolve({ ours: false, matched: false }));
      await Promise.resolve();
    };
    const switchBack = async () => {
      await appBindings.act(Promise.resolve({ status: 'picker' }));
      await appBindings.act(Promise.resolve(readyState));
      await reopen();
    };
    await openArea('search-area');
    appBindings.searchResults.append(card);
    const finishLikesCall = smoke.pendingSmokeCall();
    appBindings.openFound(found, card, () => finishLikesCall.call());
    await switchBack();
    finishLikesCall.resolve({ ours: true, matched: true });
    await Promise.resolve();
    if (document.getElementById('view-like').hidden) {
      throw new Error('old peer likes changed new card');
    }

    const finishOldLikeCall = smoke.pendingSmokeCall();
    const oldLike = appBindings.sendLike(true, () => finishOldLikeCall.call());
    await switchBack();
    const finishNewLikeCall = smoke.pendingSmokeCall();
    const newLike = appBindings.sendLike(true, () => finishNewLikeCall.call());
    finishOldLikeCall.resolve({ ours: true, matched: true });
    await oldLike;
    assertStalePeerActionsOldLikeChangedNewControls();
    finishNewLikeCall.resolve({ ours: true, matched: false });
    await newLike;
    assertStalePeerActionsCurrentLikeDidNotFinish();

    const finishBlockCall = smoke.pendingSmokeCall();
    const oldBlock = appBindings.blockViewed(() => finishBlockCall.call());
    await switchBack();
    finishBlockCall.resolve({ revocation: 'notNeeded' });
    await oldBlock;
    if (!card.isConnected || appBindings.profileView.hidden) {
      throw new Error('old block removed new card');
    }
    await appBindings.blockViewed(() => Promise.resolve({ revocation: 'notNeeded' }));
    if (card.isConnected || !appBindings.profileView.hidden) {
      throw new Error('current block did not finish');
    }
  };
  // Late safety responses must not open or unlock the next identity's shared panel.
  const assertStaleSafetyOldSafetyResultChangedNewPanel = () => {
    if (
      !document.getElementById('view-safety').disabled ||
      !document.getElementById('view-safety-panel').hidden
    ) {
      throw new Error('old safety result changed new panel');
    }
  };
  const assertStaleSafetyCurrentSafetyResultDidNotFinish = () => {
    if (
      document.getElementById('view-safety').disabled ||
      document.getElementById('view-safety-panel').hidden
    ) {
      throw new Error('current safety result did not finish');
    }
  };
  const assertStaleSafetyActiveCameraStreamSurvivedIdentityTransition = (activeStopped) => {
    if (
      !activeStopped ||
      appBindings.cameraStream !== null ||
      appBindings.cameraPending ||
      document.getElementById('view-safety-camera').textContent !==
        appApi.strings['view.safety.camera.start']
    ) {
      throw new Error('active camera stream survived identity transition');
    }
  };
  const assertStaleSafetyAnUnknownConfirmationErrorWasNotShown = (mark, confirmStatus) => {
    if (
      !mark.hidden ||
      confirmStatus.textContent !== appApi.strings['view.safety.confirm.failed']
    ) {
      throw new Error('an unknown confirmation error was not shown');
    }
  };
  const assertStaleSafetyTheFreshProfileDidNotShowThe = (mark, found) => {
    if (
      mark.hidden ||
      found.version !== 2 ||
      !document.getElementById('view-confirm').hidden ||
      document.getElementById('view-safety-state').textContent !==
        appApi.strings['view.safety.verified'] ||
      document.activeElement.id !== 'view-unverify'
    ) {
      throw new Error('the fresh profile did not show the verified mark');
    }
  };
  const assertStaleSafetyAFailedRemovalChangedTheMark = (mark, confirmStatus) => {
    if (
      mark.hidden ||
      confirmStatus.textContent !== appApi.strings['view.safety.confirm.removeFailed']
    ) {
      throw new Error('a failed removal changed the mark');
    }
  };
  const assertStaleSafetyTheMarkWasNotRemoved = (mark) => {
    if (
      !mark.hidden ||
      document.getElementById('view-confirm').hidden ||
      document.activeElement.id !== 'view-confirm'
    ) {
      throw new Error('the mark was not removed');
    }
  };
  const checkStaleCameraCapture = async (readyState, reopen) => {
    const mediaDescriptor = Object.getOwnPropertyDescriptor(navigator, 'mediaDevices');
    const finishCaptureCall = smoke.pendingSmokeCall();
    let stopped = false;
    Object.defineProperty(navigator, 'mediaDevices', {
      configurable: true,
      value: {
        getUserMedia: () => finishCaptureCall.call(),
      },
    });
    try {
      document.getElementById('view-safety-camera').click();
      await appBindings.act(Promise.resolve({ status: 'picker' }));
      finishCaptureCall.resolve({
        getTracks: () => [
          {
            stop: () => {
              stopped = true;
            },
          },
        ],
      });
      await appApi.cameraDone;
      if (!stopped) {
        throw new Error('old camera stream was not stopped');
      }
    } finally {
      if (mediaDescriptor) {
        Object.defineProperty(navigator, 'mediaDevices', mediaDescriptor);
      } else {
        delete navigator.mediaDevices;
      }
    }
    await appBindings.act(Promise.resolve(readyState));
    await reopen();
  };
  const checkStaleActiveCamera = async (readyState, reopen) => {
    let activeStopped = false;
    appBindings.cameraStream = {
      getTracks: () => [
        {
          stop: () => {
            activeStopped = true;
          },
        },
      ],
    };
    const leaving = appBindings.act(Promise.resolve({ status: 'picker' }));
    assertStaleSafetyActiveCameraStreamSurvivedIdentityTransition(activeStopped);
    await leaving;
    await appBindings.act(Promise.resolve(readyState));
    await reopen();
  };
  const checkStaleSafetyCopy = async (readyState, reopen) => {
    const copyButton = document.getElementById('copy-safety-number');
    const copyLabel = copyButton.textContent;
    const originalTimeout = globalThis.setTimeout;
    const expiries = [];
    globalThis.setTimeout = (callback, delay, ...args) => {
      if (delay === 60_000) {
        expiries.push(callback);
        return 0;
      }
      return originalTimeout(callback, delay, ...args);
    };
    try {
      let finishCopy;
      const oldCopy = appBindings.copySafety(
        () =>
          new Promise((resolve) => {
            finishCopy = resolve;
          }),
      );
      await appBindings.act(Promise.resolve({ status: 'picker' }));
      await appBindings.act(Promise.resolve(readyState));
      await reopen();
      finishCopy('old sensitive number');
      await oldCopy;
      if (copyButton.textContent !== copyLabel || expiries.length !== 1) {
        throw new Error('old safety copy changed UI or lost its expiry');
      }
    } finally {
      globalThis.setTimeout = originalTimeout;
    }
  };
  const checkSafetyConfirmationErrors = async (mark, confirmStatus) => {
    for (const code of [
      'notConnected',
      'unavailable',
      'unknownPeer',
      'staleProfile',
      'unpublished',
    ]) {
      await appBindings.confirmContact(() => Promise.reject(code));
      if (
        !mark.hidden ||
        confirmStatus.textContent !== appApi.strings[`view.safety.confirm.${code}`]
      ) {
        throw new Error(`confirmation error ${code} was not shown or changed the mark`);
      }
    }
    await appBindings.confirmContact(() => Promise.reject('storage is broken'));
    assertStaleSafetyAnUnknownConfirmationErrorWasNotShown(mark, confirmStatus);
  };
  const checkStaleSafetyVerification = async (
    readyState,
    reopen,
    found,
    safetyAnswers,
    mark,
    confirmStatus,
  ) => {
    const finishOldConfirmCall = smoke.pendingSmokeCall();
    const oldConfirm = appBindings.confirmContact(() => finishOldConfirmCall.call());
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    await reopen();
    finishOldConfirmCall.resolve({ ...found, version: 9 });
    await oldConfirm;
    if (!mark.hidden || found.version === 9 || document.getElementById('view-confirm').disabled) {
      throw new Error('old confirmation changed the new view');
    }
    await appBindings.loadSafety(safetyAnswers);
    await appBindings.confirmContact(() => Promise.resolve({ ...found, version: 2 }));
    assertStaleSafetyTheFreshProfileDidNotShowThe(mark, found);
    await smoke.shot('search-safety-verified');
    await appBindings.removeMark(() => Promise.reject(new Error('locked')));
    assertStaleSafetyAFailedRemovalChangedTheMark(mark, confirmStatus);
    await appBindings.removeMark(() => Promise.resolve());
    assertStaleSafetyTheMarkWasNotRemoved(mark);
    await reopen();
    await checkStaleSafetyCopy(readyState, reopen);
  };
  const checkStaleSafety = async () => {
    const readyState = appBindings.current;
    const found = {
      peerId: 'e'.repeat(64),
      draft: { birthYear: null, birthMonth: null, birthDay: null },
      place: '',
    };
    const card = appBindings.resultCard(found, 'stale-safety');
    const matrix = { size: 21, modules: new Array(21 * 21).fill(false) };
    const number = '12345'.repeat(12);
    const reopen = async () => {
      await openArea('search-area');
      appBindings.searchResults.append(card);
      appBindings.openFound(found, card, () => Promise.resolve({ ours: false, matched: false }));
    };
    await reopen();
    const finishOldNumberCall = smoke.pendingSmokeCall();
    const oldSafety = appBindings.loadSafety((command) =>
      command === 'contact_safety_qr' ? Promise.resolve(matrix) : finishOldNumberCall.call(),
    );
    await appBindings.act(Promise.resolve({ status: 'picker' }));
    await appBindings.act(Promise.resolve(readyState));
    await reopen();
    const finishNewNumberCall = smoke.pendingSmokeCall();
    const newSafety = appBindings.loadSafety((command) =>
      command === 'contact_safety_qr' ? Promise.resolve(matrix) : finishNewNumberCall.call(),
    );
    finishOldNumberCall.resolve(number);
    await oldSafety;
    assertStaleSafetyOldSafetyResultChangedNewPanel();
    finishNewNumberCall.resolve(number);
    await newSafety;
    assertStaleSafetyCurrentSafetyResultDidNotFinish();

    await checkStaleCameraCapture(readyState, reopen);
    await checkStaleActiveCamera(readyState, reopen);
    // Failures and answers for an earlier identity leave the mark off; only a current answer sets it.
    const safetyAnswers = (command) =>
      Promise.resolve(command === 'contact_safety_qr' ? matrix : number);
    const mark = document.getElementById('view-verified');
    const confirmStatus = document.getElementById('view-safety-scan-status');
    await appBindings.loadSafety(safetyAnswers);
    await checkSafetyConfirmationErrors(mark, confirmStatus);
    await checkStaleSafetyVerification(
      readyState,
      reopen,
      found,
      safetyAnswers,
      mark,
      confirmStatus,
    );
  };
  smoke.uiSmokeIdentityPeer = Object.freeze({
    checkStaleSearchAndChats,
    checkStalePeerActions,
    checkStaleSafety,
  });
}
