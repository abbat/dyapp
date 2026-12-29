// Render offline fictional IPC replies through the normal search and chat views.
const readmeFixture = () => {
  const russian = appApi.locale === 'ru';
  const names = russian
    ? ['\u0410\u043b\u0435\u043a\u0441', '\u0421\u0430\u0448\u0430']
    : ['Alex', 'Sasha'];
  const invitation = russian
    ? '\u0412 \u043f\u0430\u0440\u043a \u0432 \u0441\u0443\u0431\u0431\u043e\u0442\u0443?'
    : 'Want to go to the park on Saturday?';
  const reply = russian ? '\u0414\u0430\u0432\u0430\u0439!' : "Let's go!";
  const peers = ['a'.repeat(64), 'b'.repeat(64)];
  const profiles = peers.map((peerId, index) => ({
    peerId,
    version: 1,
    age: [28 + index, 28 + index],
    draft: { name: names[index], country: '', place: '', photos: [] },
  }));
  const contacts = peers.map((peerId, index) => ({ peerId, name: names[index], verified: null }));
  const message = (author, id, text) => ({
    author,
    text,
    id: [id],
    groupId: [1],
    deleted: false,
    edited: false,
    linkHosts: [],
    sentAtMs: null,
  });
  const owner = byId('peer-id').textContent;
  const messages = [message(peers[0], 1, invitation), message(owner, 2, reply)];
  const responses = {
    search_profiles: {
      profiles,
      offered: [],
      filters: {},
      partial: false,
      failures: [],
      hasMore: false,
    },
    contact_names: contacts,
    chat_history: { state: 'open', messages },
    linked_device: false,
    contact_new_device: false,
    mark_chat_read: 0,
    send_read_receipts: 0,
    chat_rows: [],
  };
  const call = (command) => {
    if (!Object.hasOwn(responses, command)) {
      throw new Error(`Unexpected README command ${command}`);
    }
    return Promise.resolve(responses[command]);
  };

  return { names, peers, messages, call };
};

smoke.captureReadme = async () => {
  const { names, peers, messages, call } = readmeFixture();
  const root = document.documentElement;
  const theme = root.dataset.theme;
  try {
    root.dataset.theme = 'light';
    await openArea('search-area');
    await smoke.waitForSignal('README search', appBindings.runSearch(call));
    const cards = [...document.querySelectorAll('#search-results [data-peer-id]')];
    if (
      cards.length !== peers.length ||
      cards.some(
        (card, index) =>
          card.dataset.peerId !== peers[index] || !card.textContent.includes(names[index]),
      )
    ) {
      throw new Error('README search did not render both fictional profiles');
    }
    await smoke.shot('readme-search');

    await openArea('chats-area');
    await appApi.chatsDone;
    await smoke.waitForSignal('README chat', appBindings.openChat(peers[0], call));
    for (const { text } of messages) {
      if (!appBindings.chatMessages.textContent.includes(text)) {
        throw new Error('README conversation did not render both fictional messages');
      }
    }
    await smoke.shot('readme-chat');
  } finally {
    if (theme) {
      root.dataset.theme = theme;
    } else {
      delete root.dataset.theme;
    }
  }
};
