// Long conversations own an internal history scroller and preserve the reader's anchor.
(() => {
  const check = (ok, reason) => {
    if (!ok) {
      throw new Error(reason);
    }
  };
  const thread = () => document.getElementById('chat-messages');
  const layout = () =>
    new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const textEntry = (fixture, id, own = false) => ({
    ...fixture.entry(own ? appBindings.current.peerId : fixture.peer, id, null),
    text: `${own ? 'Own' : 'Incoming'} message ${id}`,
  });
  const portrait = async () => {
    const source = document.createElement('canvas');
    source.width = 40;
    source.height = 160;
    const context = source.getContext('2d');
    context.fillStyle = '#c03030';
    context.fillRect(0, 0, 40, 160);
    const jpeg = await new Promise((resolve) => source.toBlob(resolve, 'image/jpeg'));
    return [...new Uint8Array(await jpeg.arrayBuffer())];
  };
  const longFixture = async () => {
    const fixture = await smoke.uiSmokeChatPhotoFixture();
    fixture.state = 'open';
    const messages = Array.from({ length: 102 }, (_, index) => textEntry(fixture, index + 1));
    messages.push({
      ...fixture.entry(fixture.peer, 103, null),
      photo: {
        mime: 'image/jpeg',
        width: 40,
        height: 160,
        size: 4096,
        hoursLeft: null,
        kept: true,
        preview: await portrait(),
      },
    });
    fixture.messages.splice(0, fixture.messages.length, ...messages);
    return fixture;
  };
  const assertViewport = () => {
    const shell = document.querySelector('.shell[data-chat-open]');
    const detail = document.getElementById('chat-detail');
    const composer = document.getElementById('chat-composer').getBoundingClientRect();
    const statusbar = document.getElementById('statusbar').getBoundingClientRect();
    const history = thread().getBoundingClientRect();
    check(shell && !detail.hidden, 'Chat viewport state is missing');
    check(
      composer.bottom <= statusbar.top + 1 &&
        statusbar.bottom <= innerHeight + 1 &&
        history.bottom <= composer.top + 1 &&
        document.documentElement.scrollHeight <= innerHeight + 1,
      'Composer or global statusbar escaped the chat viewport',
    );
  };
  const assertBottom = () => {
    check(
      thread().scrollHeight - thread().clientHeight - thread().scrollTop <= 2,
      'Chat did not preserve the latest-message anchor',
    );
  };
  const visibleAnchor = () => {
    const top = thread().getBoundingClientRect().top;
    const children = [...thread().children];
    const index = Math.max(
      0,
      children.findIndex((child) => child.getBoundingClientRect().bottom > top + 1),
    );
    return { index, offset: children[index].getBoundingClientRect().top - top };
  };
  const assertAnchor = (expected) => {
    const actual = visibleAnchor();
    check(
      actual.index === expected.index && Math.abs(actual.offset - expected.offset) <= 1,
      `Reader anchor moved: ${JSON.stringify(actual)} != ${JSON.stringify(expected)}`,
    );
  };
  const openLongChat = async (fixture) => {
    await appBindings.openChat(fixture.peer, fixture.call);
    const photos = [...thread().querySelectorAll('.chat-photo')];
    await Promise.all(photos.map((photo) => photo.ready));
    await layout();
    assertViewport();
  };
  const checkInitialSizes = async (fixture, original) => {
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
      await openLongChat(fixture);
      assertBottom();
      await smoke.shot(`chat-viewport-${width}-${height}`);
    }
  };
  const checkAnchors = async (fixture, original) => {
    thread().scrollTop = 120;
    thread().dispatchEvent(new Event('scroll'));
    const expected = visibleAnchor();
    fixture.messages.push(textEntry(fixture, 104));
    await openLongChat(fixture);
    assertAnchor(expected);
    await smoke.resizeWindow({ ...original, width: Math.round(440 * devicePixelRatio) });
    await layout();
    assertAnchor(expected);
    thread().scrollTop = thread().scrollHeight;
    thread().dispatchEvent(new Event('scroll'));
    fixture.messages.push(textEntry(fixture, 105, true));
    await openLongChat(fixture);
    assertBottom();
    await smoke.resizeWindow({ ...original, width: Math.round(1280 * devicePixelRatio) });
    await layout();
    assertBottom();
  };
  const checkDocumentFlowRejected = async (fixture) => {
    const shell = document.querySelector('.shell[data-chat-open]');
    shell.removeAttribute('data-chat-open');
    thread().style.overflow = 'visible';
    const composer = document.getElementById('chat-composer').getBoundingClientRect();
    const statusbar = document.getElementById('statusbar').getBoundingClientRect();
    check(
      composer.bottom > innerHeight + 1 || statusbar.bottom > innerHeight + 1,
      'Document-flow history did not reproduce the off-screen composer',
    );
    thread().style.overflow = '';
    await openLongChat(fixture);
  };
  smoke.checkChatViewport = async () => {
    const fixture = await longFixture();
    const [original] = await invokeTest('ui_test_window', { set: null });
    try {
      await checkInitialSizes(fixture, original);
      await checkAnchors(fixture, original);
      await checkDocumentFlowRejected(fixture);
      document.getElementById('chat-back').click();
      check(!document.querySelector('.shell[data-chat-open]'), 'Back retained chat viewport state');
    } finally {
      appBindings.closeChat();
      await smoke.resizeWindow(original);
    }
  };
})();
