// Grouping/day/time presentation and exact original action targets.
{
  const chatGroupingFixture = () => {
    const peer = '7'.repeat(64);
    const own = appBindings.current.peerId;
    const base = new Date(2026, 0, 15, 12, 0).getTime();
    const entry = (a, i, t, s) => ({ author: a, groupId: [1], id: [i], text: t, sentAtMs: s });
    const messages = [
      entry(own, 1, 'one', base),
      entry(own, 2, 'two', base + 14 * 60_000),
      entry(own, 3, 'three', base + 16 * 60_000),
      entry(peer, 4, 'four', base + 17 * 60_000),
      entry(peer, 5, 'five', base + 18 * 60_000),
      entry(own, 6, 'six', new Date(2026, 0, 16, 0, 1).getTime()),
      entry(own, 7, 'pending', null),
    ];
    const call = (command) => {
      if (command === 'chat_history') {
        return Promise.resolve({ state: 'open', messages });
      }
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
    if (appBindings.editInput.value !== 'one') {
      throw new Error('Grouping changed the Edit target');
    }
    appBindings.editCancel.click();
    document.getElementById('chat-back').click();
  };
  smoke.uiSmokeChatGrouping = Object.freeze({ checkChatGrouping });
}
