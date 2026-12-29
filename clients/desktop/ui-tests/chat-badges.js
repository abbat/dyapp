// Shared numeric chat badge geometry; section totals and unread have different semantics.
(() => {
  smoke.checkNumericBadge = (badge, count) => {
    const bounds = badge.getBoundingClientRect();
    const range = document.createRange();
    range.selectNodeContents(badge);
    const label = range.getBoundingClientRect();
    const single = String(count).length === 1;
    if (
      badge.textContent !== String(count) ||
      !badge.classList.contains('badge') ||
      badge.classList.contains('single') !== single ||
      getComputedStyle(badge).display !== 'inline-flex' ||
      bounds.width < 20 ||
      bounds.height < 20 ||
      (single ? Math.abs(bounds.width - bounds.height) > 1 : bounds.width <= bounds.height) ||
      Math.abs(label.left + label.width / 2 - (bounds.left + bounds.width / 2)) > 1 ||
      Math.abs(label.top + label.height / 2 - (bounds.top + bounds.height / 2)) > 1 ||
      badge.scrollWidth > badge.clientWidth ||
      badge.scrollHeight > badge.clientHeight
    ) {
      throw new Error(`Invalid numeric badge ${count}: ${bounds.width}×${bounds.height}`);
    }
  };
  const showUnread = async (request, unreadCount) => {
    await appApi.showChats((command) => {
      if (command === 'receive_mail') {
        return Promise.resolve(0);
      }
      if (command === 'chat_rows') {
        return Promise.resolve([{ ...request, state: 'open', unreadCount }]);
      }
      if (command === 'liked_you' || command === 'contact_names') {
        return Promise.resolve([]);
      }
      throw new Error(`unexpected unread badge command: ${command}`);
    });
  };
  smoke.checkChatBadges = async (request) => {
    for (const count of [1, 2, 9, 10, 12, 100]) {
      await showUnread(request, count);
      const badge = document.querySelector('#chat-list .meta .badge');
      smoke.checkNumericBadge(badge, count);
      if (badge.getAttribute('aria-label') !== `${appApi.strings['chats.unread']}: ${count}`) {
        throw new Error('Unread badge lost its localized accessible name');
      }
      const section = document.getElementById('chats-requests-count');
      if (getComputedStyle(badge).backgroundColor === getComputedStyle(section).backgroundColor) {
        throw new Error('Unread and section totals share accent semantics');
      }
    }
    await showUnread(request, 0);
    if (document.querySelector('#chat-list .meta .badge')) {
      throw new Error('Zero unread retained a badge');
    }
    await showUnread(request, 100);
    const badge = document.querySelector('#chat-list .meta .badge');
    badge.setAttribute('style', 'display:inline');
    let rejected = false;
    try {
      smoke.checkNumericBadge(badge, 100);
    } catch {
      rejected = true;
    } finally {
      badge.removeAttribute('style');
    }
    smoke.checkNumericBadge(document.getElementById('chats-requests-count'), 0);
    if (!rejected) {
      throw new Error('Inline row badge passed its negative control');
    }
  };
})();
