import { strings } from './locale.js';

const namespace = 'http://www.w3.org/2000/svg';
/** @type {Record<string, [string, Record<string, string | number>][]>} */
const icons = {
  pending: [
    ['circle', { cx: 12, cy: 12, r: 9 }],
    ['path', { d: 'M12 7v5l3 2' }],
  ],
  nodeAccepted: [['path', { d: 'm5 12 4 4L19 6' }]],
  deviceReceived: [
    ['rect', { x: 2, y: 6, width: 17, height: 12, rx: 2 }],
    ['path', { d: 'm6 12 3 3 6-7' }],
    ['path', { d: 'M8 21h8' }],
  ],
  read: [
    ['path', { d: 'm2 12 4 4L15 7' }],
    ['path', { d: 'm9 13 3 3L22 6' }],
  ],
};
const meanings = () => ({
  pending: strings['chats.delivery.pending'],
  nodeAccepted: strings['chats.delivery.nodeAccepted'],
  deviceReceived: strings['chats.delivery.deviceReceived'],
  read: strings['chats.delivery.read'],
});

/** @typedef {'pending' | 'nodeAccepted' | 'deviceReceived' | 'read'} DeliveryStatus */
/** @param {DeliveryStatus} status */
export const deliveryMarker = (status) => {
  const meaning = meanings()[status];
  if (!meaning || !icons[status]) {
    throw new Error(`Unknown delivery state: ${status}`);
  }
  const mark = document.createElement('span');
  mark.className = 'verification-mark delivery-marker';
  mark.dataset.deliveryState = status;
  mark.tabIndex = 0;
  mark.setAttribute('role', 'img');
  mark.setAttribute('aria-label', meaning);
  mark.title = meaning;
  const svg = document.createElementNS(namespace, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  for (const [name, attributes] of icons[status]) {
    const shape = document.createElementNS(namespace, name);
    for (const [key, value] of Object.entries(attributes)) {
      shape.setAttribute(key, String(value));
    }
    svg.append(shape);
  }
  mark.append(svg);
  return mark;
};
