import { eventDetail } from './dom.js';
import { controller as chats } from './chats-ui.js';
import { controller as removal } from './remove.js';
import { installIdentifiers } from './identifiers.js';
import { installSettingsHeadingIcons } from './settings-heading-icons.js';
import { strings, stringsShown } from './locale.js';
import './peer-names.js';
import './privacy-ui.js';
import './app.js';
import './settings-collections.js';
import './settings.js';
import './settings-nav.js';
import './passes.js';
import './remove.js';
import './devices.js';
import './search.js';
import './link.js';
import './chat-photos.js';
import './chats-ui.js';
import './chat-message.js';
import './chats-share.js';
import './favorites.js';
import './contact-notes.js';
import './saved-profiles.js';
import './received-views.js';
import './photo-settings.js';
import './media-cache.js';
import './stickers.js';
import './sticker-picker.js';
import './sticker-messages.js';
import './sticker-requests.js';
import './chat-composer.js';
import './chats-photo-send.js';
import './profile-photos.js';
import './peer-photos.js';
import './network.js';

document.addEventListener('dyapp:mail-updated', (event) => {
  const value = eventDetail(event);
  if (value === null || (typeof value === 'number' && Number.isSafeInteger(value) && value >= 0)) {
    chats.mailUpdated(value);
  }
});
document.addEventListener('dyapp:device-revoked', (event) => {
  const value = eventDetail(event);
  if (typeof value === 'string') {
    removal.deviceRevoked(value);
  }
});
stringsShown.then(() => {
  installSettingsHeadingIcons();
  installIdentifiers(strings);
});
