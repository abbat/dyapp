/**
 * @param {File} file
 * @param {import('./ipc.js').Invoke} call
 * @param {'photo' | 'qr'} purpose
 */
export const pickedBitmap = async (file, call, purpose) => {
  const maxBytes = purpose === 'qr' ? 2 * 1024 * 1024 : await call('photo_picked_byte_limit');
  if (file.size > maxBytes) {
    return Promise.reject('tooLarge');
  }
  const bytes = await file.arrayBuffer();
  await call('check_picked_image', bytes, {
    headers: { 'dyapp-image-type': file.type, 'dyapp-image-use': purpose },
  });
  return createImageBitmap(new Blob([bytes], { type: file.type })).catch(() =>
    Promise.reject('unsupported'),
  );
};
