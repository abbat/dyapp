// Conversation More disclosure, keyboard ownership and detached-row counterexamples.
(() => {
  const more = () => document.getElementById('chat-more');
  const menu = () => document.getElementById('chat-menu');
  const check = (ok, reason) => {
    if (!ok) {
      throw new Error(reason);
    }
  };
  const key = (target, value) =>
    target.dispatchEvent(
      new KeyboardEvent('keydown', { key: value, bubbles: true, cancelable: true }),
    );
  const visibleItems = () =>
    [...menu().querySelectorAll('button')].filter(
      (item) => item.getAttribute('role') === 'menuitem' && !item.hidden && !item.disabled,
    );
  const assertChrome = () => {
    check(
      more().getAttribute('aria-label') === appApi.strings['chats.more'] &&
        more().title === appApi.strings['chats.more'] &&
        more().getAttribute('aria-haspopup') === 'menu' &&
        more().getAttribute('aria-controls') === 'chat-menu' &&
        more().getAttribute('aria-expanded') === String(!menu().hidden),
      'More disclosure lost its accessible contract',
    );
    check(
      menu().parentElement === document.querySelector('#chat-detail .chat-head') &&
        menu().getAttribute('role') === 'menu' &&
        menu().getAttribute('aria-labelledby') === 'chat-more' &&
        !document.querySelector('#chat-detail > .actions') &&
        document.getElementById('chat-block').parentElement === menu(),
      'Conversation actions returned to a detached row',
    );
    for (const item of menu().querySelectorAll('button')) {
      check(
        item.getAttribute('role') === 'menuitem' && item.tabIndex === -1,
        'Menu item entered the ordinary tab order',
      );
    }
  };
  const rejectChrome = (mutate, restore) => {
    mutate();
    let rejected = false;
    try {
      assertChrome();
    } catch {
      rejected = true;
    } finally {
      restore();
    }
    check(rejected, 'Invalid More chrome passed its negative control');
  };
  const checkChromeWithNegativeControls = () => {
    assertChrome();
    rejectChrome(
      () => more().removeAttribute('aria-label'),
      () => more().setAttribute('aria-label', appApi.strings['chats.more']),
    );
    const block = document.getElementById('chat-block');
    const row = document.createElement('div');
    rejectChrome(
      () => {
        row.className = 'actions';
        row.append(block);
        document.getElementById('chat-detail').append(row);
      },
      () => {
        row.remove();
        menu().append(block);
      },
    );
  };
  const checkKeyboard = () => {
    more().click();
    check(
      !menu().hidden && document.activeElement === document.getElementById('chat-rename'),
      'More did not focus its first action',
    );
    check(
      visibleItems()
        .map((item) => item.id)
        .join() === 'chat-rename,chat-mute,chat-clear,chat-forget-packs,chat-block',
      'Open chat exposed the wrong menu actions',
    );
    key(document.activeElement, 'ArrowDown');
    check(document.activeElement.id === 'chat-mute', 'ArrowDown skipped Mute');
    key(document.activeElement, 'End');
    check(document.activeElement.id === 'chat-block', 'End did not reach Block');
    key(document.activeElement, 'Home');
    check(document.activeElement.id === 'chat-rename', 'Home did not reach Rename');
    key(document.activeElement, 'ArrowUp');
    check(document.activeElement.id === 'chat-block', 'ArrowUp did not wrap');
    key(document.activeElement, 'Escape');
    check(menu().hidden && document.activeElement === more(), 'Escape did not restore More focus');
    key(more(), 'ArrowDown');
    document.body.click();
    check(menu().hidden, 'Outside click left the menu open');
    key(more(), 'ArrowUp');
    check(document.activeElement.id === 'chat-block', 'ArrowUp did not focus the last action');
  };
  smoke.checkChatMenuChrome = checkChromeWithNegativeControls;
  smoke.checkChatMenu = async (peer, call) => {
    checkChromeWithNegativeControls();
    checkKeyboard();
    document.getElementById('chat-back').click();
    check(menu().hidden && !appBindings.activeChat, 'Back retained the menu or conversation');
    await appBindings.openChat(peer, call);
    more().click();
    document.dispatchEvent(Object.assign(new Event('dyapp:area-change'), { detail: 'chats-area' }));
    check(menu().hidden && !appBindings.activeChat, 'Area change retained the menu');
    await appBindings.openChat(peer, call);
    check(
      menu().hidden && more().getAttribute('aria-expanded') === 'false',
      'Reopen restored a stale menu',
    );
  };
})();
