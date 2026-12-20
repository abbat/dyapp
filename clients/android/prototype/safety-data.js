// Static samples and the outcomes supplied by the native operations.
export const sampleNumber =
  '12345 67890 12345 67890 12345 67890 12345 67890 12345 67890 12345 67890';

export const outcomes = {
  loading: ['ready', 'read-error'],
  verifying: ['verified', 'verify-error'],
  scanning: ['ready', 'scan-match', 'scan-invalid', 'scan-foreign'],
  copying: ['copied', 'copy-error'],
};

export const copy = {
  en: {
    title: 'Safety check',
    back: 'Back to profile',
    loading: 'Loading the safety number and QR code…',
    'read-error': 'Couldn’t load the safety number and QR code. Try again.',
    qr: 'Safety QR code for Anna',
    image: 'Choose a QR-code image',
    verifying: 'Checking the signed profile…',
    'verify-error': 'Couldn’t verify this contact. The mark was not added. Compare again to retry.',
    unverified: 'Verified mark removed.',
    'device-changed': 'This contact has a new device. Their verified mark was removed.',
    acknowledged: 'Notice dismissed. This contact remains unverified.',
    scanning: 'Reading the selected image…',
    'scan-match':
      'The QR code matches Anna. You can mark her verified after confirming your comparison.',
    'scan-invalid': 'No safety QR code was found. Choose another PNG or JPEG.',
    'scan-foreign':
      'This QR code is for a different pair of IDs. Check that you and your contact selected the right IDs.',
    copied: 'Safety number copied. The app attempts to clear it if the clipboard is unchanged.',
    'copy-error': 'Couldn’t copy the safety number. Try again.',
  },
  ru: {
    title: 'Проверка контакта',
    back: 'К профилю',
    loading: 'Загружаем номер безопасности и QR-код…',
    'read-error': 'Не удалось загрузить номер безопасности и QR-код. Повторите попытку.',
    qr: 'QR-код безопасности Анны',
    image: 'Выбрать изображение с QR-кодом',
    verifying: 'Проверяем подписанный профиль…',
    'verify-error':
      'Проверить контакт не удалось. Отметка не добавлена. Сравните номер ещё раз, чтобы повторить проверку.',
    unverified: 'Отметка о проверке снята.',
    'device-changed': 'У контакта появилось новое устройство. Отметка о проверке снята.',
    acknowledged: 'Уведомление скрыто. Контакт остаётся непроверенным.',
    scanning: 'Читаем выбранное изображение…',
    'scan-match':
      'QR-код совпадает с кодом Анны. После подтверждения сравнения можно отметить контакт как проверенный.',
    'scan-invalid': 'QR-код безопасности не найден. Выберите другой файл PNG или JPEG.',
    'scan-foreign':
      'Этот QR-код предназначен для другой пары ID. Проверьте, что у вас и у контакта выбраны нужные ID.',
    copied:
      'Номер безопасности скопирован. Приложение попытается очистить буфер обмена, если он не изменится.',
    'copy-error': 'Не удалось скопировать номер безопасности. Повторите попытку.',
  },
};
