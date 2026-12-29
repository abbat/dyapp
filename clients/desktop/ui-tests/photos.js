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
const checkIdentityAvatars = smoke.uiSmokeIdentityAvatars;
// Other people's photos: lists ask only for thumbnails, the view for full images under the download
// setting, and a refused blob keeps the letters and is asked for again on the next view.
const checkPeerPhotos = smoke.uiSmokePeerPhotos;
const addRealPhoto = async () => {
  const source = document.createElement('canvas');
  source.width = 640;
  source.height = 640;
  const context = source.getContext('2d');
  const pixels = context.createImageData(640, 640);
  for (let index = 0; index < pixels.data.length; index += 4) {
    pixels.data[index] = 255;
    pixels.data[index + 1] = (index * 17) % 64;
    pixels.data[index + 2] = (index * 13) % 64;
    pixels.data[index + 3] = 255;
  }
  context.putImageData(pixels, 0, 0);
  const jpeg = await new Promise((resolve) => {
    source.toBlob(resolve, 'image/jpeg');
  });
  const png = await new Promise((resolve) => source.toBlob(resolve, 'image/png'));
  if (!png || !jpeg) {
    throw new Error('could not encode the profile photo fixtures');
  }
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
    const bands = expected[index];
    for (const [band, color] of bands.entries()) {
      const y = Math.floor((canvas.height * (band + 0.5)) / bands.length);
      const pixel = context.getImageData(canvas.width >> 1, y, 1, 1).data;
      const channel = color === 'red' ? 0 : 2;
      if (pixel[3] !== 255 || pixel[channel] <= pixel[2 - channel] + 64) {
        throw new Error(`profile photo ${index + 1} did not render ${color} in band ${band + 1}`);
      }
    }
  }
};
const checkNativePhotoFrame = async (name) => {
  await smoke.shot(
    name,
    () => {
      // No pre-capture action is required.
    },
    async () => {
      const canvas = photoTiles()[0]?.querySelector('canvas');
      const bounds = canvas?.getBoundingClientRect();
      if (!bounds?.width || canvas.hidden) {
        throw new Error(`${name}: no visible native photo tile`);
      }
      const points = [1, 3].map((part) => [
        Math.floor((bounds.left + bounds.width / 2) * devicePixelRatio),
        Math.floor((bounds.top + (bounds.height * part) / 4) * devicePixelRatio),
      ]);
      const pixels = await invokeTest('ui_test_pixels', { points });
      if (pixels.length === 0) {
        return;
      }
      for (const [index, channel] of [0, 2].entries()) {
        const pixel = pixels[index];
        if (pixel[3] !== 255 || pixel[channel] <= pixel[2 - channel] + 64) {
          throw new Error(
            `${name}: native frame band ${index + 1} has RGBA ${pixel.join(',')}; expected ${index ? 'blue' : 'red'}`,
          );
        }
      }
    },
  );
};
const requireSavedPhoto = async (phase) => {
  const view = await smoke.waitForSignal(
    `native draft readback: ${phase}`,
    appBindings.invoke('load_profile'),
  );
  const count = view.draft.photos.length;
  if (count !== 1) {
    throw new Error(`${phase}: native draft has ${count} photo references; expected one`);
  }
  await openArea('profile-area');
  await smoke.waitForSignal(`photo preview: ${phase}`, checkDraftPhotoPixels([['red', 'blue']]));
};
const checkSavedPhotoNavigation = async () => {
  const about = byId('profile-about');
  const savedAbout = about.value;
  const unsavedAbout = `${savedAbout}\nUnsaved native photo navigation`;
  about.value = unsavedAbout;
  about.dispatchEvent(new Event('input', { bubbles: true }));
  await smoke.waitForSignal('unsaved About assessment', appBindings.profileInputReady());
  try {
    const initial = await appBindings.invoke('load_profile');
    const photos = JSON.stringify(initial.draft.photos);
    const revision = JSON.stringify(initial.photoRevision);
    await checkNativePhotoFrame('profile-photo-startup');
    for (const area of ['search-area', 'chats-area', 'settings']) {
      await openArea(area);
      await openArea('profile-area');
      await smoke.waitForSignal(
        `native photo backing store after ${area}`,
        checkDraftPhotoPixels([['red', 'blue']]),
      );
      if (about.value !== unsavedAbout) {
        throw new Error(`${area}: unsaved About edit was lost`);
      }
      const current = await appBindings.invoke('load_profile');
      if (JSON.stringify(current.draft.photos) !== photos) {
        throw new Error(`${area}: draft photo hashes changed during navigation`);
      }
      if (JSON.stringify(current.photoRevision) !== revision) {
        throw new Error(`${area}: draft photo revision changed during navigation`);
      }
      await checkNativePhotoFrame(`profile-photo-${area.replace('-area', '')}`);
    }
  } finally {
    about.value = savedAbout;
    about.dispatchEvent(new Event('input', { bubbles: true }));
    await smoke.waitForSignal('restored About assessment', appBindings.profileInputReady());
  }
};
const draftFixture = async (color) => {
  const image = document.createElement('canvas');
  image.width = image.height = 64;
  const context = image.getContext('2d');
  context.fillStyle = color;
  context.fillRect(0, 0, image.width, image.height);
  const png = await new Promise((resolve) => image.toBlob(resolve, 'image/png'));
  if (!png) {
    throw new Error('could not encode the draft photo fixture');
  }
  return new File([png], `${color}.png`, { type: 'image/png' });
};
const orientedJpeg = async () => {
  const image = document.createElement('canvas');
  image.width = image.height = 64;
  const context = image.getContext('2d');
  context.fillStyle = 'red';
  context.fillRect(0, 0, 32, 64);
  context.fillStyle = 'blue';
  context.fillRect(32, 0, 32, 64);
  const jpeg = await new Promise((resolve) => image.toBlob(resolve, 'image/jpeg'));
  if (!jpeg) {
    throw new Error('could not encode an oriented profile photo');
  }
  // Insert an APP1 segment after JPEG SOI. TIFF IFD0 has one SHORT: Orientation = 6.
  const exif = new Uint8Array(36);
  exif.set([0xff, 0xe1, 0, 34]);
  exif.set(new TextEncoder().encode('Exif'), 4);
  const tiff = new DataView(exif.buffer, 10);
  tiff.setUint16(0, 0x4d_4d); // Big endian.
  tiff.setUint16(2, 42); // TIFF magic.
  tiff.setUint32(4, 8); // IFD0 offset.
  tiff.setUint16(8, 1); // One entry.
  tiff.setUint16(10, 0x01_12); // Orientation tag.
  tiff.setUint16(12, 3); // SHORT.
  tiff.setUint32(14, 1); // One value.
  tiff.setUint16(18, 6); // Rotate clockwise.
  return new File([jpeg.slice(0, 2), exif, jpeg.slice(2)], 'rotate-right.jpg', {
    type: 'image/jpeg',
  });
};
const exerciseDraftPhotos = async () => {
  const png = ['red'];
  const jpeg = ['red', 'blue'];
  await appBindings.addProfilePhoto(await draftFixture('red'));
  await checkDraftPhotoPixels([png]);
  await appBindings.addProfilePhoto(await orientedJpeg());
  await smoke.waitForSignal(
    'oriented JPEG preview after upload',
    checkDraftPhotoPixels([png, jpeg]),
  );

  await openArea('settings', 'network');
  await openArea('profile-area');
  await smoke.waitForSignal(
    'oriented JPEG preview after reopening',
    checkDraftPhotoPixels([png, jpeg]),
  );

  const beforeMove = appApi.profilePhotoChanged;
  photoTiles()[0].querySelector('.right').click();
  const moved = appApi.profilePhotoChanged;
  if (!moved || moved === beforeMove) {
    throw new Error('profile photo move was not submitted');
  }
  await smoke.waitForSignal('profile photo move', moved);
  await checkDraftPhotoPixels([jpeg, png]);

  photoTiles()[1].querySelector('.remove').click();
  byId('photo-remove-confirm').click();
  const removed = appApi.profilePhotoChanged;
  if (!removed || removed === moved) {
    throw new Error('profile photo removal was not submitted');
  }
  await smoke.waitForSignal('profile photo removal', removed);
  await requireSavedPhoto('before restart');
};
const shownSide = () => document.querySelector('#view-photos .main canvas')?.width ?? 0;
const photoSteps = {
  // Over a real node: the thumbnail on the card and in the view, then the full image.
  'photo-seen': async (peer) => {
    await liveFound(peer);
    await appApi.peerPhotosShown;
    const thumbnail = shownSide();
    if (!thumbnail) {
      throw new Error(`no thumbnail in the view: ${byId('view-status').textContent}`);
    }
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
  checkSavedDraftPhoto: async () => {
    await requireSavedPhoto('after restart');
    await checkSavedPhotoNavigation();
  },
  checkChatPhoto,
  checkProfilePhotos,
  checkIdentityAvatars,
  checkPeerPhotos,
  photoSteps,
});
