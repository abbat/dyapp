// Real-node steps; the pack request starts offline, then both clients complete the exchange.
(() => {
  const check = (ok, why) => {
    if (!ok) {
      throw new Error(why);
    }
  };
  const same = (left, right) => JSON.stringify(left) === JSON.stringify(right);
  const get = (id) => document.getElementById(id);
  const selection = (peerId, message) => ({
    identityId: appBindings.current.peerId,
    selection: { peerId, groupId: message.groupId, author: message.author, id: message.id },
  });
  // Lazy image/status controllers publish through the DOM, so observe their completion.
  const shown = (read, what) =>
    new Promise((resolve, reject) => {
      const observer = new MutationObserver(update);
      const timer = startTimer(() => {
        observer.disconnect();
        reject(new Error(`Timed out: ${what}`));
      }, 30_000);
      function update() {
        const value = read();
        if (value) {
          observer.disconnect();
          stopTimer(timer);
          resolve(value);
        }
      }
      observer.observe(appBindings.chatMessages, {
        subtree: true,
        childList: true,
        attributes: true,
        characterData: true,
      });
      update();
    });
  const history = async (peer) =>
    (await appBindings.invoke('chat_history', { peerId: peer })).messages;
  const received = async (peer, timeout = 30_000) => {
    const deadline = performance.now() + timeout;
    do {
      // Each completed node pass is the next observation, without a fixed interval.
      await appBindings.invoke('receive_mail');
      const message = (await history(peer)).find((item) => item.author === peer && item.sticker);
      if (message) {
        return message;
      }
    } while (performance.now() < deadline);
    throw new Error('Sticker did not reach the other client');
  };
  const metadata = (message, packId) => {
    check(
      message.sticker && !message.text && !message.photo && !message.deleted,
      'Sticker became another message kind',
    );
    const sticker = message.sticker;
    check(
      sticker.sha256.map((byte) => byte.toString(16).padStart(2, '0')).join('') ===
        '83e7a26e05ed89fa9d6732336ca8cb93b0dceb591df75ebcb9bd72eece9bf82c',
      'Sticker pixels identify another fixture',
    );
    check(
      sticker.emoji === '😺' &&
        sticker.packName === 'Native smoke cats' &&
        same(sticker.packId, packId),
      'Sticker fallback or pack ID changed',
    );
    check(
      Object.keys(sticker).sort().join() === 'emoji,packId,packName,sha256',
      'Sticker exposed a media capability',
    );
  };
  const open = async (peer) => {
    await openArea('chats-area');
    await appApi.chatsDone;
    await appBindings.openChat(peer);
    check(
      appBindings.activeChat?.state === 'open',
      'Sticker flow requires the established conversation',
    );
  };
  const row = (own = false) =>
    [...appBindings.chatMessages.querySelectorAll('.sticker-message')].find(
      (item) => item.classList.contains('out') === own,
    );
  const send = async (peer, packId) => {
    const before = (await history(peer)).filter((message) => message.sticker).length;
    appBindings.chatInput.value = 'keep sticker draft';
    appBindings.chatInput.dispatchEvent(new Event('input'));
    get('chat-stickers').click();
    await appApi.stickersShown;
    const pack = [...get('sticker-picker-choices').children].find(
      (button) => button.dataset.pack === JSON.stringify(packId),
    );
    check(pack && !pack.disabled, 'Saved pack is missing from the real picker');
    pack.click();
    await appApi.stickersShown;
    const choice = get('sticker-picker-grid').querySelector('button');
    check(
      choice && !choice.disabled && choice.querySelector('canvas'),
      'Real picker has no validated thumbnail',
    );
    choice.click();
    await appApi.stickerSent;
    check(
      !get('sticker-picker').open && appBindings.chatInput.value === 'keep sticker draft',
      'Sticker send failed or cleared the text draft',
    );
    const after = (await history(peer)).filter((message) => message.sticker);
    check(after.length === before + 1, 'Picker send did not persist exactly one sticker');
    metadata(after.at(-1), packId);
    const recent = await appBindings.invoke('recent_sticker_page', {
      identityId: appBindings.current.peerId,
      after: 0,
    });
    check(
      recent.entries.some((entry) => same(entry.packId, packId) && entry.emoji === '😺'),
      'Sent sticker did not enter recents',
    );
  };
  const requestState = (peer, message) =>
    appBindings.invoke('chat_sticker_pack_status', selection(peer, message));
  const changePermission = async (peer, confirm) => {
    await open(peer);
    get('chat-more').click();
    const button = get('chat-forget-packs');
    check(
      !button.disabled && button.getClientRects().length > 0,
      'Forget shared packs is unavailable',
    );
    button.click();
    const dialog = get('chat-forget-packs-dialog');
    check(dialog.open, 'Forget shared packs did not open its confirmation');
    const closed = new Promise((resolve) =>
      dialog.addEventListener('close', resolve, { once: true }),
    );
    get(confirm ? 'chat-forget-packs-confirm' : 'chat-forget-packs-cancel').click();
    await smoke.waitForSignal('shared pack confirmation closes', closed);
    check(!dialog.open, 'Shared pack confirmation stayed open after the action');
    check(appBindings.activeChat?.state === 'open', 'Forgetting packs closed the conversation');
  };
  const steps = {
    'sticker-permission-cancel': (peer) => changePermission(peer, false),
    'sticker-permission-confirm': (peer) => changePermission(peer, true),
    'sticker-permission-share': async (peer) => {
      await smoke.waitForSignal('contact accepts the chat', appBindings.invoke('receive_mail'));
      await open(peer);
      await send(peer, await smoke.stickerFileChecks.readback());
    },
    'sticker-permission-request': async (peer) => {
      const message = await received(peer);
      check(
        (await requestState(peer, message)).state === 'new',
        'The second contact already has the pack',
      );
      const status = await appBindings.invoke('change_sticker_pack_request', {
        ...selection(peer, message),
        action: { kind: 'request', generation: null },
      });
      check(status.state === 'waiting', 'The second contact did not stage a late pack request');
      await smoke.waitForSignal(
        'deliver exact late request to the node',
        appBindings.invoke('receive_mail'),
      );
    },
    'sticker-permission-receive': async (peer) => {
      await smoke.waitForSignal('apply the late pack request', appBindings.invoke('receive_mail'));
      await open(peer);
    },
    'sticker-send': async (peer) => {
      await smoke.stickerFileChecks.importPack();
      const packId = await smoke.stickerFileChecks.readback();
      await open(peer);
      await send(peer, packId);
      await smoke.shot('stickers-peer-send');
    },
    'sticker-request': async (peer) => {
      await appBindings.invoke('set_auto_download_mode', { mode: 'onTap' });
      const message = await received(peer);
      metadata(message, message.sticker.packId);
      await open(peer);
      const bubble = row();
      check(bubble, 'Received sticker has no row');
      bubble.scrollIntoView({ block: 'center' });
      const load = bubble.querySelector('[data-action="load-sticker"]');
      await shown(
        () => !load.disabled && bubble.textContent.includes(appApi.strings['stickerImage.tap']),
        'manual sticker load',
      );
      load.click();
      await appApi.stickerImageLoaded;
      check(
        !bubble.querySelector('canvas') &&
          bubble.textContent.includes('😺') &&
          bubble.textContent.includes('Native smoke cats') &&
          ['unavailable', 'failed'].some((key) =>
            bubble.textContent.includes(appApi.strings[`stickerImage.${key}`]),
          ),
        `Expired media lost its safe fallback: ${bubble.textContent}`,
      );
      check(
        (await requestState(peer, message)).state === 'new',
        'Unexpected pack intent before Add',
      );
      const add = await shown(
        () => bubble.querySelector('[data-action="add"]:not(:disabled)'),
        'Add pack',
      );
      add.click();
      await appApi.stickerRequestChanged;
      await appApi.stickerRequestDelivered;
      const pending = await requestState(peer, message);
      check(
        pending.state === 'waiting' && pending.generation?.length === 16,
        'Offline sender request was not retained',
      );
      check(
        (
          await appBindings.invoke('saved_sticker_packs', {
            identityId: appBindings.current.peerId,
            after: null,
          })
        ).entries.length === 0,
        'Pack appeared before its offline owner answered',
      );
      await smoke.shot('stickers-peer-waiting');
    },
    'sticker-answer': async (peer) => {
      // This is a fresh sender process: the request arrived while it was stopped.
      const packId = await smoke.stickerFileChecks.readback();
      // Keep durable response retries alive until the recipient saves and replies.
      metadata(
        await smoke.withTransition('sticker-peer-fetch', () => received(peer, 90_000)),
        packId,
      );
      check(
        (await history(peer)).filter((message) => message.sticker).length === 2,
        'Reply or hidden request changed visible history',
      );
    },
    'sticker-save-reply': async (peer) => {
      const message = await received(peer);
      await smoke.withTransition('sticker-peer-fetch', async () => {
        const deadline = performance.now() + 90_000;
        let status;
        do {
          await appBindings.invoke('receive_mail');
          status = await requestState(peer, message);
          if (status.state === 'saved') {
            break;
          }
          check(status.state !== 'failed', `Pack download failed: ${status.failure}`);
        } while (performance.now() < deadline);
        check(
          status.state === 'saved' && status.generation === null,
          `Requested pack did not save after sender restart: ${status.state}`,
        );
      });
      const packId = await smoke.stickerFileChecks.readback();
      metadata(message, packId);
      await open(peer);
      const bubble = row();
      check(bubble, 'Saved sticker has no row');
      bubble.scrollIntoView({ block: 'center' });
      const canvas = await shown(() => bubble.querySelector('canvas'), 'saved-pack pixels');
      check(
        canvas.width > 0 && canvas.width <= 512 && canvas.height > 0 && canvas.height <= 512,
        'Saved pack did not recover bounded pixels after individual media expiry',
      );
      await send(peer, packId);
      await smoke.shot('stickers-peer-saved-reply');
    },
    'sticker-reply-seen': async (peer) => {
      const reply = await received(peer);
      metadata(reply, await smoke.stickerFileChecks.readback());
      await open(peer);
      check(row(), 'Returned sticker has no visible row after restart');
      check(
        (await history(peer)).filter((message) => message.sticker).length === 2,
        'Reply or hidden packet projection changed after restart',
      );
      await smoke.shot('stickers-peer-reply-seen');
    },
  };
  smoke.stickerPeerChecks = { steps };
})();
