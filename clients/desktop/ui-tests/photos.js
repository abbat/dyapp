// A photo in a chat: the list row, the placeholder, the blur until Show or acceptance, expiry, an
// undecodable preview, the text actions a photo must not offer, the tap on the original and
// sending a photo without its metadata.
const checkChatPhoto = async () => {
  await smoke.uiSmokeChatPhotoIdentity(await smoke.uiSmokeChatPhotoFixture());
  const fixture = await smoke.uiSmokeChatPhotoFixture();
  await smoke.uiSmokeChatPhotoRender(fixture);

  await smoke.uiSmokeChatPhotoSend(fixture);

  await smoke.uiSmokePhotoSettings();
};
// The profile editor: the status line for a bad file, adding, the limit at six, moving with focus
// kept, removal behind its dialog, the form busy state, and the photo line of the publish dialog.
const checkProfilePhotos = smoke.uiSmokeProfilePhotos;
// Other people's photos: lists ask only for thumbnails, the view for full images under the download
// setting, and a refused blob keeps the letters and is asked for again on the next view.
const checkPeerPhotos = smoke.uiSmokePeerPhotos;
const addRealPhoto = async () => {
  const source = document.createElement('canvas');
  source.width = 640;
  source.height = 640;
  source.getContext('2d').fillRect(0, 0, 640, 640);
  const jpeg = await new Promise((resolve) => {
    source.toBlob(resolve, 'image/jpeg');
  });
  const png = await new Promise((resolve) => source.toBlob(resolve, 'image/png'));
  if (!png || !jpeg) throw new Error('could not encode the profile photo fixtures');
  const oversized = await png.slice(0, 33).arrayBuffer();
  const header = new DataView(oversized);
  header.setUint32(16, 9000);
  header.setUint32(20, 9000);
  await openArea('profile-area');
  await appBindings.addProfilePhoto(new File([oversized], 'oversized.png', { type: 'image/png' }));
  if (byId('profile-status').textContent !== appApi.strings['profile.photoTooLarge']) {
    throw new Error('oversized profile photo geometry was not rejected before bitmap decoding');
  }
  await appBindings.addProfilePhoto(new File([jpeg], 'photo.jpg', { type: 'image/jpeg' }));
  if (byId('profile-photos').children.length !== 1) {
    throw new Error(`the photo was not added: ${byId('profile-status').textContent}`);
  }
};
const photoTiles = () => [...byId('profile-photos').children];
const checkDraftPhotoPixels = async (expected) => {
  const tiles = photoTiles();
  if (tiles.length !== expected.length) {
    throw new Error(`expected ${expected.length} photo tiles, received ${tiles.length}`);
  }
  await Promise.all(tiles.map((tile) => tile.ready));
  for (const [index, tile] of tiles.entries()) {
    const canvas = tile.querySelector('canvas');
    const context = canvas?.getContext('2d');
    if (!context || canvas.hidden || !canvas.getBoundingClientRect().width) {
      throw new Error(`profile photo ${index + 1} has no visible preview`);
    }
    const pixel = context.getImageData(canvas.width >> 1, canvas.height >> 1, 1, 1).data;
    const channel = expected[index] === 'red' ? 0 : 2;
    if (pixel[3] !== 255 || pixel[channel] <= pixel[2 - channel]) {
      throw new Error(`profile photo ${index + 1} did not render the ${expected[index]} fixture`);
    }
  }
};
const requireSavedPhoto = async (phase) => {
  const view = await smoke.waitForSignal(
    `native draft readback: ${phase}`,
    appBindings.invoke('load_profile'),
  );
  const count = view.draft.photos.length;
  if (count !== 1)
    throw new Error(`${phase}: native draft has ${count} photo references; expected one`);
  await openArea('profile-area');
  await smoke.waitForSignal(`photo preview: ${phase}`, checkDraftPhotoPixels(['red']));
};
const draftFixture = async (color) => {
  const image = document.createElement('canvas');
  image.width = image.height = 64;
  const context = image.getContext('2d');
  context.fillStyle = color;
  context.fillRect(0, 0, image.width, image.height);
  const png = await new Promise((resolve) => image.toBlob(resolve, 'image/png'));
  if (!png) throw new Error('could not encode the draft photo fixture');
  return new File([png], `${color}.png`, { type: 'image/png' });
};
const exerciseDraftPhotos = async () => {
  await appBindings.addProfilePhoto(await draftFixture('red'));
  await checkDraftPhotoPixels(['red']);
  await openArea('settings', 'network');
  await openArea('profile-area');
  await checkDraftPhotoPixels(['red']);

  await appBindings.addProfilePhoto(await draftFixture('blue'));
  await checkDraftPhotoPixels(['red', 'blue']);
  photoTiles()[0].querySelector('.right').click();
  await appApi.profilePhotoChanged;
  await checkDraftPhotoPixels(['blue', 'red']);

  photoTiles()[0].querySelector('.remove').click();
  byId('photo-remove-confirm').click();
  await appApi.profilePhotoChanged;
  await requireSavedPhoto('before restart');
};
const shownSide = () => document.querySelector('#view-photos .main canvas')?.width ?? 0;
const photoSteps = {
  // Over a real node: the thumbnail on the card and in the view, then the full image.
  'photo-seen': async (peer) => {
    await liveFound(peer);
    await appApi.peerPhotosShown;
    const thumbnail = shownSide();
    if (!thumbnail) throw new Error(`no thumbnail in the view: ${byId('view-status').textContent}`);
    const load = byId('view-photo-load');
    if (!load.hidden) {
      load.click();
      await appApi.peerPhotoLoaded;
    }
    if (shownSide() !== 640) {
      throw new Error(`no full image, side ${shownSide()}: ${byId('view-status').textContent}`);
    }
    byId('view-back').click();
    await livePoll(
      () => document.querySelector(`#search-results [data-peer-id="${peer}"] .avatar canvas`),
      'the thumbnail on the card',
    );
  },
};
smoke.uiSmokePhotos = Object.freeze({
  addRealPhoto,
  exerciseDraftPhotos,
  checkSavedDraftPhoto: () => requireSavedPhoto('after restart'),
  checkChatPhoto,
  checkProfilePhotos,
  checkPeerPhotos,
  photoSteps,
});
