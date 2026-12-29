import { byId as domById } from './dom.js';
import { chatInput, newDeviceNotice } from './elements.js';
import { identityState, identityCurrent } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings } from './locale.js';

/** @type {string | null} */
let newDevicePeer = null;
/** @typedef {{ peerId: string, generation: number, request: number }} DeviceTarget */
/** @type {DeviceTarget | null} */
let deviceAckTarget = null;
/** @param {string | null} peerId @param {number} request */
const showNewDevice = (peerId, request) => {
  newDevicePeer = peerId;
  newDeviceNotice.hidden = peerId === null;
  domById('chat-new-device-ack', HTMLButtonElement).disabled =
    deviceAckTarget !== null &&
    deviceAckTarget.peerId === peerId &&
    identityCurrent(deviceAckTarget.generation) &&
    deviceAckTarget.request === request;
};
/** @param {import('./ipc.js').Invoke} call */
const linkedDevice = async (call) => {
  try {
    return (await call('linked_device')) === true;
  } catch {
    return false;
  }
};
/** @param {import('./ipc.js').Invoke} call @param {string} peerId */
const newDeviceFlag = async (peerId, call) => {
  try {
    return await call('contact_new_device', { peerId });
  } catch {
    return null;
  }
};
/** @param {(peerId: string, call: import('./ipc.js').Invoke) => Promise<void>} openChat
 * @param {() => number} currentRequest @param {import('./ipc.js').Invoke} [call] */
const acknowledgeDevice = async (openChat, currentRequest, call = invoke) => {
  const peerId = newDevicePeer;
  if (!peerId) {
    return;
  }
  const generation = identityState.generation;
  const request = currentRequest();
  const shown = () =>
    identityCurrent(generation) && newDevicePeer === peerId && request === currentRequest();
  const acknowledge = domById('chat-new-device-ack', HTMLButtonElement);
  if (acknowledge.disabled) {
    return;
  }
  const target = { peerId, generation, request };
  deviceAckTarget = target;
  acknowledge.disabled = true;
  try {
    await call('acknowledge_new_device', { peerId });
    if (!shown()) {
      return;
    }
    showNewDevice(null, currentRequest());
    // Reopening supersedes a load that read the flag before the acknowledgement.
    const opening = openChat(peerId, call);
    const reopened = currentRequest();
    await opening;
    if (
      deviceAckTarget === target &&
      identityCurrent(generation) &&
      reopened === currentRequest()
    ) {
      (chatInput.disabled ? domById('chat-back', HTMLButtonElement) : chatInput).focus();
    }
  } catch {
    if (shown()) {
      const status = domById('chats-status', HTMLParagraphElement);
      status.textContent = strings['chats.newDevice.failed'];
      status.classList.remove('error');
      domById('chats-open-network', HTMLElement).hidden = true;
    }
  } finally {
    if (deviceAckTarget === target) {
      deviceAckTarget = null;
      acknowledge.disabled = false;
    }
  }
};

const currentNewDevicePeer = () => newDevicePeer;

export { acknowledgeDevice, currentNewDevicePeer, linkedDevice, newDeviceFlag, showNewDevice };
