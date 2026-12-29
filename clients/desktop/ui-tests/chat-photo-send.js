// Chat photo sending smoke preserves metadata, refusal and Attach recovery assertions.
(() => {
  const textDraft = 'keep text while sending a photo';
  const checkTextDraft = () => {
    if (appBindings.chatInput.value !== textDraft) {
      throw new Error('sending a photo changed the text draft');
    }
  };
  const taggedPhoto = (original) => {
    const secret = [...new TextEncoder().encode('GPS-SECRET')];
    const plain = [...new Uint8Array(original)];
    const tagged = new File(
      [
        new Uint8Array([
          ...plain.slice(0, 2),
          0xff,
          0xe1,
          0,
          secret.length + 2,
          ...secret,
          ...plain.slice(2),
        ]),
      ],
      'a.jpg',
      { type: 'image/jpeg' },
    );
    return { secret, tagged };
  };
  const checkSentPhoto = async (fixture, secret, tagged) => {
    const { peer, call } = fixture;
    await appBindings.sendChatPhoto(tagged, call);
    checkTextDraft();
    const holds = (bytes) =>
      bytes.some((_, at) => secret.every((byte, i) => bytes[at + i] === byte));
    const { body, headers } = fixture.sent;
    if (
      headers['dyapp-peer-id'] !== peer ||
      headers['dyapp-width'] !== '8' ||
      headers['dyapp-height'] !== '8' ||
      !(body instanceof Uint8Array) ||
      body.length !== 8 * 8 * 4
    ) {
      throw new Error(`the photo pixels were not sent: ${headers['dyapp-width']}`);
    }
    if (holds([...body])) {
      throw new Error('the metadata left the page');
    }
  };
  const checkQueuedPhoto = async (fixture, tagged) => {
    const before = fixture.photoSends;
    fixture.sends.push('queued');
    await appBindings.sendChatPhoto(tagged, fixture.call);
    checkTextDraft();
    if (
      document.getElementById('chat-compose-status').textContent !==
        appApi.strings['chats.queued'] ||
      fixture.photoSends !== before + 1 ||
      document.getElementById('chat-attach').disabled
    ) {
      throw new Error('a queued photo lost its status, retried or kept Attach disabled');
    }
  };
  const checkRefusedPhotos = async (fixture, tagged) => {
    const { sends, call } = fixture;
    const { strings } = appApi;
    const status = document.getElementById('chat-compose-status');
    const refused = async (file, key) => {
      await appBindings.sendChatPhoto(file, call);
      checkTextDraft();
      if (status.textContent !== strings[key]) {
        throw new Error(`no ${key}: ${status.textContent}`);
      }
    };
    sends.push('full');
    await refused(tagged, 'chats.photoFull');
    sends.push('notConnected');
    await refused(tagged, 'chats.notConnected');
    sends.push('peerUnavailable');
    await refused(tagged, 'chats.photoPeerUnavailable');
    const retryCopy =
      appApi.locale === 'ru'
        ? 'Не удалось отправить фото. При повторной попытке выберите его снова.'
        : 'Couldn’t send the photo. Choose it again when you retry.';
    if (!appApi.pseudoLocale && status.textContent !== retryCopy) {
      throw new Error('the refused photo did not explain how to choose it again');
    }
    await refused(new File(['GIF89a'], 'a.gif', { type: 'image/gif' }), 'chats.photoUnsupported');
    await refused(
      new File([new Uint8Array(4)], 'a.png', { type: 'image/png' }),
      'chats.photoUnsupported',
    );
    const source = document.createElement('canvas');
    const png = await new Promise((resolve) => source.toBlob(resolve, 'image/png'));
    if (!png) {
      throw new Error('could not encode the chat photo fixture');
    }
    const oversized = await png.slice(0, 33).arrayBuffer();
    const header = new DataView(oversized);
    header.setUint32(16, 9000);
    header.setUint32(20, 9000);
    const before = fixture.photoSends;
    await refused(
      new File([oversized], 'oversized.png', { type: 'image/png' }),
      'chats.photoTooLarge',
    );
    if (fixture.photoSends !== before) {
      throw new Error('oversized input reached the send command');
    }
    if (document.getElementById('chat-attach').disabled) {
      throw new Error('Attach stayed off');
    }
    document.getElementById('chat-back').click();
    await appApi.showChats(() => Promise.resolve([]));
  };
  smoke.uiSmokeChatPhotoSend = async (fixture) => {
    if (document.getElementById('chat-attach').hidden) {
      throw new Error('an open chat hid Attach');
    }
    appBindings.chatInput.value = textDraft;
    const { secret, tagged } = taggedPhoto(fixture.original);
    await checkSentPhoto(fixture, secret, tagged);
    await checkQueuedPhoto(fixture, tagged);
    await checkRefusedPhotos(fixture, tagged);
  };
})();
