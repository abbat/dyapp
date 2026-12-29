// Scoped fixture/assertion helpers and shared smoke scenarios.
{
  const peerName = '<mark>Anna</mark>';
  const publicNameFixture = () => {
    const peer = 'd'.repeat(64);
    let verified = false;
    const found = {
      peerId: peer,
      version: 1,
      place: '',
      draft: {
        name: peerName,
        gender: 1,
        relationshipGoal: 1,
        birthYear: null,
        birthMonth: null,
        birthDay: null,
        country: '',
      },
    };
    const call = (command, args) => {
      if (command === 'search_profiles') {
        return Promise.resolve({ profiles: [found], offered: [], partial: false, failures: [] });
      }
      if (command === 'contact_names') {
        return Promise.resolve(
          args.peerIds.map((peerId) => ({ peerId, name: peerName, verified })),
        );
      }
      if (command === 'confirm_contact') {
        verified = true;
        return Promise.resolve(found);
      }
      if (command === 'unverify_contact') {
        verified = false;
        return Promise.resolve();
      }
      return Promise.resolve(0);
    };
    return { peer, found, call };
  };
  const assertPublicNameTheViewLostTheNameOrThe = (title, peerShort) => {
    if (
      !title.textContent.includes(peerName) ||
      !title.textContent.includes(peerShort) ||
      !title.querySelector('.verification-mark') ||
      title.querySelector('mark') ||
      document.getElementById('view-peer').textContent !== peerShort
    ) {
      throw new Error(`the view lost the name or the Peer ID: ${title.textContent}`);
    }
  };
  const publicMarker = (card, mark) => {
    const marker = card.querySelector('.verification-mark');
    return (
      marker?.getAttribute('aria-label') === appApi.strings[mark] &&
      marker.querySelector('use').getAttribute('href') ===
        (mark === 'peer.verified' ? '#i-shield-check' : '#i-shield-question') &&
      !card.textContent.includes(appApi.strings[mark]) &&
      !card.querySelector('mark')
    );
  };
  const checkPublicNameEditor = async () => {
    const input = document.getElementById('profile-name');
    const before = input.value;
    input.value = 'Anna';
    if ((await appBindings.profileDraft()).name !== 'Anna') {
      throw new Error('the draft lost the public name');
    }
    input.value = before;
    await smoke.shot('profile-public-name');
    const fields = appBindings.publicFields({
      name: 'Anna',
      birthYear: null,
      birthMonth: null,
      birthDay: null,
    });
    if (fields[0] !== `${appApi.strings['profile.name']}: Anna`) {
      throw new Error('the publish list left out the public name');
    }
    let refused = '';
    await appBindings
      .saveProfile(() => Promise.reject('invalidName'))
      .catch((error) => {
        refused = error;
      });
    if (refused !== appApi.strings['profile.nameInvalid']) {
      throw new Error(`a refused public name was not explained: ${refused}`);
    }
    await appBindings
      .saveProfile(() => Promise.reject('invalidHeight'))
      .catch((error) => {
        refused = error;
      });
    if (refused !== appApi.strings['profile.heightInvalid']) {
      throw new Error(`a refused height was not explained: ${refused}`);
    }
    await appBindings
      .saveProfile(() => Promise.reject('invalidAbout'))
      .catch((error) => {
        refused = error;
      });
    if (refused !== appApi.strings['profile.aboutInvalid']) {
      throw new Error(`a refused about was not explained: ${refused}`);
    }
  };
  const checkPublicName = async () => {
    await openArea('profile-area');
    await checkPublicNameEditor();
    await openArea('search-area');
    const { peer, found, call } = publicNameFixture();
    await appBindings.runSearch(call);
    const card = liveRow('search-results', peer);
    const marked = (mark) => publicMarker(card, mark);
    if (!marked('peer.unverified')) {
      throw new Error(`no unverified card: ${card.textContent}`);
    }
    if (card.querySelector('.avatar').textContent !== appBindings.shortPeerId(peer).slice(1, 3)) {
      throw new Error('the avatar left the short Peer ID');
    }
    await smoke.shot('search-public-name');
    appBindings.openFound(found, card, call);
    const title = document.getElementById('view-title');
    const peerShort = appBindings.shortPeerId(peer);
    assertPublicNameTheViewLostTheNameOrThe(title, peerShort);
    const gender = appApi.strings['profile.value.gender.Woman'];
    if (byId('view-summary').textContent.includes(gender)) {
      throw new Error('the profile summary duplicated gender');
    }
    const fields = [...byId('view-fields').children];
    const genderLabel = appApi.strings['profile.field.gender'];
    const genderFacts = fields.filter(
      (field, index) =>
        field.tagName === 'DT' &&
        field.textContent === genderLabel &&
        fields[index + 1]?.textContent === gender,
    );
    if (genderFacts.length !== 1) {
      throw new Error('the facts card did not retain exactly one gender entry');
    }
    if (
      document.querySelector('#profile-view > .card:not([hidden])') !==
      byId('view-fields').parentElement
    ) {
      throw new Error('the facts card is not first among detail cards');
    }
    const peerRow = byId('view-peer').parentElement;
    if (
      peerRow.previousElementSibling !== byId('view-fields') ||
      peerRow.nextElementSibling.id !== 'view-claims'
    ) {
      throw new Error('the short Peer ID is not the last profile fact');
    }
    await identityChecks.checkCopy('copy-view-peer', peer);
    await appBindings.confirmContact(call);
    if (!marked('peer.verified')) {
      throw new Error('the card did not follow the mark');
    }
    await appBindings.removeMark(call);
    if (!marked('peer.unverified')) {
      throw new Error('the card did not follow the removed mark');
    }
    document.getElementById('view-back').click();
    appBindings.clearSearch();
    document.dispatchEvent(new Event('dyapp:identity-change'));
  };
  // Mute: the action and the row follow the stored flag, and a refusal leaves both alone.
  const chatMuteFixture = () => {
    const fixture = {};
    const peer = 'd'.repeat(64);
    fixture.muted = false;
    fixture.refuse = null;
    const call = (command, args) => {
      if (command === 'chat_rows') {
        return Promise.resolve([
          {
            peerId: peer,
            state: 'open',
            lastMessage: null,
            preview: { body: { kind: 'empty' }, forwarded: false, sentAtMs: null },
            unreadCount: 1,
            activeRecently: false,
            muted: fixture.muted,
          },
        ]);
      }
      if (command === 'chat_history') {
        return Promise.resolve({
          state: 'open',
          messages: [],
          activeRecently: false,
          muted: fixture.muted,
        });
      }
      if (command === 'contact_names') {
        return Promise.resolve([{ peerId: peer, name: '', verified: null }]);
      }
      if (command === 'set_muted') {
        if (fixture.refuse) {
          return Promise.reject(fixture.refuse);
        }
        ({ muted: fixture.muted } = args);
      }
      return Promise.resolve(0);
    };
    return Object.assign(fixture, { peer, call });
  };
  const checkChatMute = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const fixture = chatMuteFixture();
    const { peer, call } = fixture;
    await appApi.showChats(call);
    await appBindings.openChat(peer, call);
    const button = document.getElementById('chat-mute');
    const shows = (key, mark) =>
      button.textContent === appApi.strings[key] &&
      liveRow('chat-list', peer).textContent.includes(appApi.strings['chats.muted']) === mark;
    if (!shows('chats.mute', false)) {
      throw new Error('an unmuted chat looks muted');
    }
    await appBindings.muteChat(call);
    if (!fixture.muted || !shows('chats.unmute', true)) {
      throw new Error('Mute did not show');
    }
    fixture.refuse = 'disk full';
    await appBindings.muteChat(call);
    if (
      !fixture.muted ||
      !shows('chats.unmute', true) ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.muteFailed']
    ) {
      throw new Error('a refused unmute did not explain itself');
    }
    fixture.refuse = null;
    await appBindings.muteChat(call);
    if (fixture.muted || !shows('chats.mute', false)) {
      throw new Error('Unmute did not show');
    }
    document.getElementById('chat-back').click();
    document.dispatchEvent(new Event('dyapp:identity-change'));
  };
  // A shared profile link renders as a card that opens the page; Share sends one to an open chat.
  const profileShareFixture = () => {
    const chatPeer = '7'.repeat(64);
    const sharedPeer = '8'.repeat(64);
    const requestPeer = '9'.repeat(64);
    const link = {
      author: chatPeer,
      groupId: [4],
      id: [5],
      text: `dyapp-profile:1:${sharedPeer}`,
      sharedPeer,
      forwarded: false,
      deleted: false,
      edited: false,
      sentAtMs: null,
    };
    const rows = [
      {
        peerId: chatPeer,
        state: 'open',
        lastMessage: link,
        preview: {
          body: { kind: 'profile', peerId: sharedPeer },
          forwarded: false,
          sentAtMs: null,
        },
        unreadCount: 0,
      },
      {
        peerId: sharedPeer,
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
    const found = {
      peerId: sharedPeer,
      draft: { birthYear: null, birthMonth: null, birthDay: null },
    };
    const fixture = {
      chatPeer,
      sharedPeer,
      rows,
      link,
      found,
      shareError: null,
      fetchError: null,
      sharedArgs: undefined,
    };
    fixture.call = profileShareCall(fixture);
    return fixture;
  };
  const readSharedProfile = (fixture, args) => {
    if (args.peerId !== fixture.sharedPeer) {
      throw new Error('card fetched another peer');
    }
    return fixture.fetchError ? Promise.reject(fixture.fetchError) : Promise.resolve(fixture.found);
  };
  const profileShareCall = (fixture) => {
    const handlers = {
      chat_history: () => Promise.resolve({ state: 'open', messages: [fixture.link] }),
      mark_chat_read: () => Promise.resolve(0),
      chat_rows: (args) =>
        Promise.resolve(
          args?.sharedPeer === fixture.sharedPeer
            ? fixture.rows.filter((row) => row.peerId === fixture.chatPeer)
            : fixture.rows,
        ),
      shared_profile: (args) => readSharedProfile(fixture, args),
      contact_verified: () => Promise.resolve(false),
      peer_likes: () => Promise.resolve({ ours: false, matched: false }),
      share_profile: (args) => {
        fixture.sharedArgs = args;
        return fixture.shareError ? Promise.reject(fixture.shareError) : Promise.resolve([6]);
      },
    };
    return (command, args) => {
      if (typeof command === 'string' && Object.hasOwn(handlers, command)) {
        return handlers[command](args);
      }
      return Promise.reject('notConnected');
    };
  };
  const assertSharePicker = (chatPeer) => {
    if (
      !appBindings.forwardDialog.open ||
      appBindings.forwardSelect.options.length !== 1 ||
      appBindings.forwardSelect.value !== chatPeer ||
      document.getElementById('chat-forward-title').textContent !==
        appApi.strings['chats.shareTitle'] ||
      appBindings.forwardConfirm.textContent !== appApi.strings['chats.share']
    ) {
      throw new Error('Share picker included a request or the shared peer');
    }
  };
  const assertProfileShared = (fixture, sharedPeer, chatPeer) => {
    if (
      fixture.sharedArgs?.peerId !== sharedPeer ||
      fixture.sharedArgs.targetPeerId !== chatPeer ||
      appBindings.forwardDialog.open ||
      appBindings.activeChat?.peerId !== chatPeer ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.shareSent']
    ) {
      throw new Error('Share did not send the profile to the chosen chat');
    }
  };
  const assertProfileShareChatPreviewDidNotNameTheShared = (chatPeer, text) => {
    if (
      !document.querySelector(`#chat-list [data-peer-id="${chatPeer}"]`)?.textContent.includes(text)
    ) {
      throw new Error('chat preview did not name the shared profile');
    }
  };
  const assertProfileShareFailedProfileCardWasSilent = () => {
    if (
      !appBindings.profileView.hidden ||
      appBindings.chatComposeStatus.textContent !== appApi.strings['chats.profileFailed']
    ) {
      throw new Error('failed profile card was silent');
    }
  };
  const assertProfileShareFailedShareClosedThePicker = () => {
    if (
      !appBindings.forwardDialog.open ||
      appBindings.forwardConfirm.disabled ||
      !appBindings.forwardError.textContent.includes(appApi.strings['chats.shareFailed'])
    ) {
      throw new Error('failed Share closed the picker');
    }
  };
  const checkProfileShare = async () => {
    await openArea('chats-area');
    await appApi.chatsDone;
    const fixture = profileShareFixture();
    const { chatPeer, sharedPeer, rows, call } = fixture;
    appBindings.renderChatRows(rows);
    const text = `${appApi.strings['chats.profileCard']} ${appApi.shortPeerId(sharedPeer)}`;
    assertProfileShareChatPreviewDidNotNameTheShared(chatPeer, text);
    await appBindings.openChat(chatPeer, call);
    const card = appBindings.chatMessages.querySelector(`button[data-peer-id="${sharedPeer}"]`);
    if (
      !card ||
      card.textContent !== text ||
      appBindings.chatMessages.textContent.includes('dyapp-profile:')
    ) {
      throw new Error('profile link did not render as a card');
    }
    fixture.fetchError = 'unpublished';
    card.click();
    await appApi.sharedOpened;
    assertProfileShareFailedProfileCardWasSilent();
    appBindings.chatComposeStatus.textContent = '';
    fixture.fetchError = 'blocked';
    card.click();
    await appApi.sharedOpened;
    assertProfileShareFailedProfileCardWasSilent();
    fixture.fetchError = null;
    card.click();
    await appApi.sharedOpened;
    if (appBindings.profileView.hidden || appBindings.viewed?.found.peerId !== sharedPeer) {
      throw new Error('profile card did not open the page');
    }
    if (!document.getElementById('view-share')) {
      throw new Error('profile page has no Share');
    }
    await appBindings.openShare(sharedPeer, call);
    assertSharePicker(chatPeer);
    fixture.shareError = 'nodeFailed';
    await appBindings.shareProfile(call);
    assertProfileShareFailedShareClosedThePicker();
    fixture.shareError = null;
    await appBindings.shareProfile(call);
    assertProfileShared(fixture, sharedPeer, chatPeer);
    appBindings.closeFound();
    document.getElementById('chat-back').click();
  };
  const checkLoadedProfileInput = async () => {
    const fields = [
      'birth-day',
      'profile-height',
      'profile-interests',
      'profile-seeking-age-to',
    ].map((id) => document.getElementById(id));
    for (const field of fields) {
      field.setCustomValidity('retired assessment');
    }
    await appBindings.showProfile();
    if (fields.some((field) => !field.checkValidity())) {
      throw new Error('loaded profile retained a retired field error');
    }
  };
  const checkReplacedInputAssessment = async () => {
    const input = document.getElementById('profile-interests');
    const original = appBindings.profileTextInput().interests;
    const held = smoke.pendingSmokeCall();
    const pending = appBindings.assessProfileInput(() => held.call());
    try {
      await smoke.waitForSignal('input assessment admission', held.started);
      appApi.showProfileInterests([...original, 'replacement']);
      held.reject('invalidInterests');
      await smoke.waitForSignal('replaced input assessment', pending);
      if (!input.checkValidity()) {
        throw new Error('old assessment invalidated replacement input');
      }
    } finally {
      appApi.showProfileInterests(original);
      held.resolve({});
    }
  };
  const checkRetiredInputAssessment = async () => {
    const ready = appBindings.current;
    const snapshot = JSON.stringify(appBindings.profileTextInput());
    const held = smoke.pendingSmokeCall();
    const pending = appBindings.assessProfileInput(() => held.call());
    try {
      await smoke.waitForSignal('old owner assessment admission', held.started);
      await appBindings.act(Promise.resolve({ status: 'picker' }));
      await appBindings.act(Promise.resolve(ready));
      await openArea('profile-area');
      if (JSON.stringify(appBindings.profileTextInput()) !== snapshot) {
        throw new Error('reopened-input ownership calibration changed its text');
      }
      held.reject('invalidInterests');
      await smoke.waitForSignal('retired owner assessment', pending);
      if (!document.getElementById('profile-interests').checkValidity()) {
        throw new Error('old assessment invalidated an equal reopened editor');
      }
    } finally {
      held.resolve({});
    }
  };
  const requireGap = (name, actual, minimum) => {
    if (actual + 0.5 < minimum) {
      throw new Error(`${name}: measured ${actual.toFixed(2)}px, expected at least ${minimum}px`);
    }
  };
  const space = (name) =>
    Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name));
  const rectanglesOverlap = (a, b) =>
    a.left < b.right - 0.5 &&
    a.right > b.left + 0.5 &&
    a.top < b.bottom - 0.5 &&
    a.bottom > b.top + 0.5;
  const checkTagSeparation = (elements, name) => {
    const bounds = elements.map((element) => element.getBoundingClientRect());
    for (const [index, a] of bounds.entries()) {
      for (const b of bounds.slice(index + 1)) {
        if (rectanglesOverlap(a, b)) {
          throw new Error(`${name} rectangles intersect`);
        }
      }
    }
    for (const [index, a] of bounds.slice(0, -1).entries()) {
      const b = bounds[index + 1];
      const gap = b.top >= a.bottom - 0.5 ? b.top - a.bottom : b.left - a.right;
      requireGap(`${name} ${index + 1} sibling gap`, gap, space('--space-2'));
    }
  };
  const checkDismissibleTags = (list) => {
    const tags = [...list.children];
    if (tags.length === 0) {
      return;
    }
    const buttons = tags.map((tag) => {
      if (!tag.classList.contains('dismissible-tag')) {
        throw new Error(`${list.id}: removable row is not a dismissible tag`);
      }
      const label = tag.querySelector(':scope > span');
      const button = tag.querySelector(':scope > button');
      if (!label || !button) {
        throw new Error(`${list.id}: tag label or close button is missing`);
      }
      const accessible = `${appApi.strings['remove.action']}: ${label.textContent}`;
      if (button.getAttribute('aria-label') !== accessible || button.title !== accessible) {
        throw new Error(`${list.id}: close button lost its full accessible name`);
      }
      if (!button.querySelector('svg[aria-hidden="true"] use[href="#i-remove"]')) {
        throw new Error(`${list.id}: close button has no decorative cross icon`);
      }
      const bounds = button.getBoundingClientRect();
      if (bounds.width + 0.5 < 24 || bounds.height + 0.5 < 24) {
        throw new Error(`${list.id}: close target is ${bounds.width}x${bounds.height}px`);
      }
      return button;
    });
    checkTagSeparation(tags, `${list.id} tags`);
    checkTagSeparation(buttons, `${list.id} close targets`);
    buttons[0].focus();
    const bounds = buttons[0].getBoundingClientRect();
    const style = getComputedStyle(buttons[0]);
    const extent = Number.parseFloat(style.outlineWidth) + Number.parseFloat(style.outlineOffset);
    if (
      Number.parseFloat(style.outlineWidth) < 3 ||
      bounds.left - extent < 0 ||
      bounds.right + extent > window.innerWidth ||
      bounds.top - extent < 0 ||
      bounds.bottom + extent > window.innerHeight
    ) {
      throw new Error(`${list.id}: close focus outline is clipped`);
    }
  };
  const rejectGeometryMutation = (
    list,
    mutate,
    restore,
    check = () => checkDismissibleTags(list),
  ) => {
    mutate();
    let rejected = false;
    try {
      check();
    } catch {
      rejected = true;
    }
    restore();
    if (!rejected) {
      throw new Error(`${list.id}: invalid geometry negative control passed`);
    }
  };
  const activateButton = async (button, key, name) => {
    button.focus();
    if (!/^(?:Linux|Win)/u.test(navigator.platform)) {
      button.click();
      return;
    }
    const clicked = new Promise((resolve) => {
      button.addEventListener('click', (event) => event.isTrusted && resolve(), { once: true });
    });
    await smoke.waitForSignal(name, Promise.all([clicked, invokeTest('ui_test_key', { key })]));
  };
  const checkInterestGeometry = () => {
    const input = byId('profile-interests');
    const add = byId('profile-interest-add');
    const hint = byId('profile-interests-hint');
    const birth = input.closest('.card').querySelector('h2[data-i18n="profile.birth"]');
    if (!birth) {
      throw new Error('Birth heading is missing from the interest editor');
    }
    requireGap(
      'interest input to Add',
      add.getBoundingClientRect().top - input.getBoundingClientRect().bottom,
      space('--space-2'),
    );
    requireGap(
      'Add interest to hint',
      hint.getBoundingClientRect().top - add.getBoundingClientRect().bottom,
      space('--space-1'),
    );
    requireGap(
      'interest hint to Birth',
      birth.getBoundingClientRect().top - hint.getBoundingClientRect().bottom,
      space('--space-3'),
    );
    checkDismissibleTags(byId('profile-interest-items'));
  };
  const checkInterestGeometryFixtures = async () => {
    const [original] = await invokeTest('ui_test_window', { set: null });
    const fixtures = [
      [],
      ['first', 'middle'],
      ['книги', 'настолки', 'шахматы', 'путешествия и прогулки'],
      Array.from({ length: 32 }, (_, index) => `interest ${index + 1}`),
      ['x'.repeat(64), 'second'],
    ];
    try {
      for (const fixture of fixtures) {
        appApi.showProfileInterests(fixture);
        for (const width of [1280, 440]) {
          await smoke.resizeWindow({
            ...original,
            width: Math.round(width * devicePixelRatio),
          });
          checkInterestGeometry();
          if (fixture.length === 2 && width === 1280) {
            const list = byId('profile-interest-items');
            rejectGeometryMutation(
              list,
              () => (list.style.gap = '0px'),
              () => (list.style.gap = ''),
            );
            const add = byId('profile-interest-add');
            rejectGeometryMutation(
              list,
              () => (add.style.marginTop = '0px'),
              () => (add.style.marginTop = ''),
              checkInterestGeometry,
            );
            const button = list.querySelector('button');
            const accessible = button.getAttribute('aria-label');
            rejectGeometryMutation(
              list,
              () => button.removeAttribute('aria-label'),
              () => button.setAttribute('aria-label', accessible),
            );
          }
        }
      }
    } finally {
      await smoke.resizeWindow(original);
      appApi.showProfileInterests([]);
    }
    appApi.showProfileInterests(['книги', 'настолки', 'шахматы', 'путешествия и прогулки']);
    await smoke.shot('profile-interest-tags');
    appApi.showProfileInterests([]);
  };
  const checkInterestKeyboard = async () => {
    const list = byId('profile-interest-items');
    const input = byId('profile-interests');
    const cases = [
      { index: 0, key: 'Return', focus: 0, remaining: ['middle', 'last'] },
      { index: 1, key: 'Space', focus: 1, remaining: ['first', 'last'] },
      { index: 2, key: 'Return', focus: 1, remaining: ['first', 'middle'] },
      { index: 0, key: 'Space', focus: -1, remaining: [] },
    ];
    for (const test of cases) {
      appApi.showProfileInterests(
        test.index === 0 && test.remaining.length === 0 ? ['only'] : ['first', 'middle', 'last'],
      );
      await activateButton(
        list.querySelectorAll('button')[test.index],
        test.key,
        `interest removal ${test.index} by ${test.key}`,
      );
      const labels = [...list.querySelectorAll('li > span')].map((label) => label.textContent);
      if (JSON.stringify(labels) !== JSON.stringify(test.remaining)) {
        throw new Error(`interest removal ${test.index} changed the wrong tags`);
      }
      const expected = test.focus < 0 ? input : list.querySelectorAll('button')[test.focus];
      if (document.activeElement !== expected) {
        throw new Error(`interest removal ${test.index} moved focus incorrectly`);
      }
      await smoke.waitForSignal('interest removal assessment', appBindings.profileInputReady());
    }
  };
  const checkInterestListEdits = async () => {
    const input = document.getElementById('profile-interests');
    appApi.showProfileInterests([]);
    /** @param {string} text */
    const paste = (text) => {
      const transfer = new DataTransfer();
      transfer.setData('text/plain', text);
      input.dispatchEvent(
        new ClipboardEvent('paste', { clipboardData: transfer, cancelable: true }),
      );
    };
    const accepted = new Promise((resolve) =>
      input.addEventListener('change', resolve, { once: true }),
    );
    paste('  Музыка  \nJazz, blues\n\n');
    await smoke.waitForSignal('interest paste', accepted);
    const added = new Promise((resolve) =>
      input.addEventListener('change', resolve, { once: true }),
    );
    input.value = 'Books; Art';
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', cancelable: true }));
    await smoke.waitForSignal('typed interest', added);
    if (
      (await appBindings.profileDraft()).interests.join('|') !== 'музыка|jazz, blues|books; art'
    ) {
      throw new Error('interest editor lost tags or punctuation');
    }
    const list = document.getElementById('profile-interest-items');
    list.querySelector('li:last-child button').click();
    if (!list.contains(document.activeElement)) {
      throw new Error('focus left the list after removing an interest');
    }
    const rejected = new Promise((resolve) =>
      input.addEventListener('invalid', resolve, { once: true }),
    );
    paste(new Array(33).fill('music').join('\n'));
    await smoke.waitForSignal('rejected interest paste', rejected);
    if (appBindings.profileTextInput().interests.join('|') !== 'музыка|jazz, blues') {
      throw new Error('over-limit paste partially changed the list');
    }
  };
  const checkInterests = async () => {
    await openArea('profile-area');
    await checkLoadedProfileInput();
    await checkReplacedInputAssessment();
    await checkRetiredInputAssessment();
    const before = appBindings.profileTextInput().interests;
    await checkInterestListEdits();
    await checkInterestGeometryFixtures();
    await checkInterestKeyboard();
    const input = document.getElementById('profile-interests');
    appApi.showProfileInterests(['Музыка', 'Jazz, blues']);
    if (!input.checkValidity()) {
      throw new Error('loaded interests retained an old error');
    }
    const canonical = ['музыка', 'jazz, blues'];
    const typedDraft = await appBindings.profileDraft();
    await appBindings.saveProfile(() =>
      Promise.resolve({
        draft: { ...typedDraft, interests: canonical },
        ages: null,
      }),
    );
    if (appBindings.profileTextInput().interests.join('|') !== canonical.join('|')) {
      throw new Error('save did not show canonical interests');
    }
    const fields = appBindings.publicFields({
      ...(await appBindings.profileDraft()),
      interests: canonical,
    });
    if (!fields.includes(`${appApi.strings['profile.interests']}: ${canonical.join('; ')}`)) {
      throw new Error('public preview lost canonical interests');
    }
    await smoke.shot('profile-interests');
    let refusal;
    await appBindings
      .saveProfile(() => Promise.reject('invalidInterests'))
      .catch((error) => {
        refusal = error;
      });
    if (refusal !== appApi.strings['profile.interestsInvalid']) {
      throw new Error('interest error not explained');
    }
    appApi.showProfileInterests([]);
    if ((await appBindings.profileDraft()).interests.length > 0) {
      throw new Error('clearing interests retained tags');
    }
    appApi.showProfileInterests(before);
    await checkInterestSearchInput();
  };
  const checkSearchFilterGeometry = () => {
    const previousWidth = document.body.style.width;
    try {
      for (const width of ['720px', '360px']) {
        document.body.style.width = width;
        const interest = byId('search-interest-row').getBoundingClientRect();
        for (const id of [
          'search-age-min',
          'search-age-max',
          'search-height-min',
          'search-height-max',
          'search-country',
          'search-place',
        ]) {
          const field = byId(id).getBoundingClientRect();
          if (field.bottom > interest.top + 1) {
            throw new Error(`${id} is bottom-aligned with the interest hint at ${width}`);
          }
        }
        const mutual = byId('search-mutual-row').getBoundingClientRect();
        if (mutual.top - interest.bottom < 8) {
          throw new Error(`mutual search touches the locality field at ${width}`);
        }
        const form = byId('search');
        if (form.scrollWidth > form.clientWidth) {
          throw new Error(`search filters overflow at ${width}`);
        }
      }
    } finally {
      document.body.style.width = previousWidth;
    }
  };
  const checkInterestSearchInput = async () => {
    await openArea('search-area');
    const search = document.getElementById('search-interest');
    // The core trims the interest and builds its condition from the offered fields.
    appBindings.showSearchFilters(
      [19],
      {
        age: true,
        height: true,
        interest: true,
        country: true,
        place: true,
        mutual: true,
      },
      ['DE'],
    );
    const country = byId('search-country');
    country.value = 'DE';
    const localized = new Intl.DisplayNames([appApi.locale], { type: 'region' }).of('DE');
    if (country.selectedOptions[0].textContent !== localized) {
      throw new Error('country picker did not expose the localized ISO choice');
    }
    country.value = '';
    country.dispatchEvent(new Event('input', { bubbles: true }));
    if (
      appBindings.searchQuery().country ||
      country.selectedOptions[0].textContent !== appApi.strings['search.any']
    ) {
      throw new Error('unrestricted country was not preserved in the query');
    }
    country.value = 'DE';
    country.dispatchEvent(new Event('input', { bubbles: true }));
    checkSearchFilterGeometry();
    search.value = ' Музыка ';
    const query = appBindings.searchQuery();
    if (query.interest !== ' Музыка ' || !query.offered?.includes(19)) {
      throw new Error('interest filter was not sent');
    }
    await smoke.shot('search-interest');
    appBindings.showSearchFilters([], {});
    if (appBindings.searchQuery().interest || appBindings.searchQuery().country) {
      throw new Error('unsupported interest or country filter leaked into query');
    }
    search.value = '';
  };
  const canonicalInterests = ['музыка', 'jazz, blues'];
  const pasteInterests = async (text, signalName) => {
    const input = byId('profile-interests');
    const listener = new AbortController();
    const completed = new Promise((resolve) =>
      input.addEventListener(signalName, resolve, { once: true, signal: listener.signal }),
    );
    try {
      const transfer = new DataTransfer();
      transfer.setData('text/plain', text);
      input.dispatchEvent(
        new ClipboardEvent('paste', { clipboardData: transfer, cancelable: true }),
      );
      await smoke.waitForSignal(`interest paste ${signalName}`, completed);
    } finally {
      listener.abort();
    }
  };
  const pasteProfileInterests = () => pasteInterests('  Музыка  \nJazz, blues\n\n', 'change');
  const requireProfileInterests = async (expected = canonicalInterests) => {
    const { draft } = await smoke.waitForSignal(
      'native interest readback',
      appBindings.invoke('load_profile'),
    );
    const rendered = Array.from(
      byId('profile-interest-items').querySelectorAll('li > span'),
      (label) => label.textContent,
    );
    if (JSON.stringify(draft.interests) !== JSON.stringify(expected)) {
      throw new Error(`Stored interests did not retain ${JSON.stringify(expected)}`);
    }
    if (JSON.stringify(rendered) !== JSON.stringify(expected)) {
      throw new Error(`Rendered interests did not retain ${JSON.stringify(expected)}`);
    }
  };
  const rejectOverLimitProfileInterests = async () => {
    const input = byId('profile-interests');
    const overflow = Array.from({ length: 33 }, (_, index) => `overflow ${index}`).join('\n');
    await pasteInterests(overflow, 'invalid');
    if (input.validationMessage !== appApi.strings['profile.interestsInvalid']) {
      throw new Error(`Unexpected interest rejection: ${input.validationMessage}`);
    }
    await requireProfileInterests();
    input.dispatchEvent(new Event('input'));
  };
  const removeProfileInterests = () => {
    const list = byId('profile-interest-items');
    const count = list.children.length;
    for (let removed = 0; removed < count; removed++) {
      list.querySelector('button').click();
    }
  };
  const addExcludedCompanies = async (text, expected) => {
    byId('search-company-entry').value = text;
    const items = byId('search-company-items');
    const rendered = new Promise((resolve, reject) => {
      const observer = new MutationObserver(() => {
        clearTimeout(deadline);
        observer.disconnect();
        resolve(undefined);
      });
      const deadline = setTimeout(() => {
        observer.disconnect();
        reject(new Error('Excluded companies did not render'));
      }, 10_000);
      observer.observe(items, { childList: true });
    });
    byId('search-company-add').click();
    await rendered;
    const names = Array.from(items.children, (row) => row.firstChild?.textContent?.trim());
    if (JSON.stringify(names) !== JSON.stringify(expected)) {
      throw new Error(`Excluded companies changed: ${JSON.stringify(names)}`);
    }
  };
  const checkCompanyActionGeometry = () => {
    const entry = byId('search-company-entry').getBoundingClientRect();
    const add = byId('search-company-add').getBoundingClientRect();
    const legacy = byId('search-company-import').getBoundingClientRect();
    requireGap('company textarea to Add', add.top - entry.bottom, space('--space-2'));
    requireGap('company textarea to Import', legacy.top - entry.bottom, space('--space-2'));
    requireGap(
      'company Add to Import',
      legacy.top >= add.bottom - 0.5 ? legacy.top - add.bottom : legacy.left - add.right,
      space('--space-2'),
    );
  };
  let companyComponentChecked = false;
  const checkExcludedCompanyComponent = async (literal) => {
    const items = byId('search-company-items');
    const entry = byId('search-company-entry');
    checkDismissibleTags(items);
    await activateButton(items.querySelectorAll('button')[0], 'Return', 'company first removal');
    if (document.activeElement !== items.querySelectorAll('button')[0]) {
      throw new Error('company first removal did not focus the next tag');
    }
    await addExcludedCompanies(literal, ['Another, Inc', 'ACME CORP', literal]);
    await activateButton(items.querySelectorAll('button')[1], 'Space', 'company middle removal');
    if (document.activeElement !== items.querySelectorAll('button')[1]) {
      throw new Error('company middle removal did not focus the next tag');
    }
    await addExcludedCompanies('ACME CORP', ['Another, Inc', literal, 'ACME CORP']);
    await activateButton(items.querySelectorAll('button')[2], 'Return', 'company last removal');
    if (document.activeElement !== entry) {
      throw new Error('company last removal did not focus the company editor');
    }
    await addExcludedCompanies('ACME CORP', ['Another, Inc', literal, 'ACME CORP']);
    const [original] = await invokeTest('ui_test_window', { set: null });
    try {
      for (const width of [1280, 440]) {
        await smoke.resizeWindow({
          ...original,
          width: Math.round(width * devicePixelRatio),
        });
        checkCompanyActionGeometry();
        checkDismissibleTags(items);
      }
    } finally {
      await smoke.resizeWindow(original);
    }
  };
  const fillEmployerFilter = async (mode, text, company) => {
    if (mode !== 'exclude') {
      company.value = text;
    } else if (text) {
      const literal = 'Unlisted employer; Inc, LLC';
      await addExcludedCompanies(literal, [literal]);
      await addExcludedCompanies(text, [literal, 'Another, Inc', 'ACME CORP']);
      if (!companyComponentChecked) {
        await checkExcludedCompanyComponent(literal);
        companyComponentChecked = true;
      }
    } else {
      byId('search-company-items').lastElementChild.querySelector('button').click();
    }
  };
  smoke.uiSmokeNativeListEdits = Object.freeze({
    pasteProfileInterests,
    requireProfileInterests,
    rejectOverLimitProfileInterests,
    removeProfileInterests,
    fillEmployerFilter,
  });
  smoke.uiSmokeNamesPublic = Object.freeze({
    checkPublicName,
    checkChatMute,
    checkProfileShare,
    checkInterests,
  });
}
