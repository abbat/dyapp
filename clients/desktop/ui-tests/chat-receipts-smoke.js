// Delivery/read markers and visibility-aware receipt behavior.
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
      if (command === 'chat_history') {
        return Promise.resolve({ state: 'open', messages });
      }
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
  smoke.assertDeliveryMarker = assertDeliveryMarker;
  smoke.uiSmokeChatReceipts = Object.freeze({ checkChatRead });
}
