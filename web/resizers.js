// Drag handles that resize a part of the page (step 13d, UI round 4): the timeline's height and the card
// column's width. Each handle works with the mouse or a finger (drag), the keyboard (arrow keys, Home resets)
// and a double click (resets). The size is kept in the browser (localStorage) for the next visit: only a
// number of pixels, nothing about the visitor.
//
// What this file does, function by function:
// 1. makeResizer: wires one handle to the part it resizes.
//    - applySize: sets the size, kept between `minimum()` and `maximum()`; saves it when `storageKey` is given.
//    - forgetSize: back to the default size next visit (double click, Home).
//    - savedSize: the size kept from the last visit, if it is a number.

const KEYBOARD_STEP = 24;

// `handle`: the separator element; `target`: what is resized; `property`: "height" or "width";
// `direction`: 1 when dragging right/down grows the target, -1 when it shrinks it;
// `defaultSize`, `minimum`, `maximum`: functions giving pixels (the window can change size).
export function makeResizer({ handle, target, property, direction, defaultSize, minimum, maximum, storageKey }) {
  const isHeight = property === "height";
  handle.setAttribute("role", "separator");
  handle.setAttribute("aria-orientation", isHeight ? "horizontal" : "vertical");
  handle.tabIndex = 0;
  const currentSize = () => target.getBoundingClientRect()[property];
  const resize = (size) => applySize({ handle, target, property, size, minimum, maximum, storageKey });
  // The first size is not saved: only a size the visitor chose is kept for the next visit.
  applySize({ handle, target, property, size: savedSize(storageKey) ?? defaultSize(), minimum, maximum, storageKey: null });
  handle.addEventListener("pointerdown", (event) => {
    event.preventDefault();
    handle.setPointerCapture(event.pointerId);
    const start = isHeight ? event.clientY : event.clientX;
    const startSize = currentSize();
    const move = (moveEvent) => {
      const position = isHeight ? moveEvent.clientY : moveEvent.clientX;
      resize(startSize + direction * (position - start));
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", () => handle.removeEventListener("pointermove", move), { once: true });
  });
  handle.addEventListener("keydown", (event) => {
    const grow = isHeight ? { ArrowUp: -1, ArrowDown: 1 } : { ArrowLeft: -1, ArrowRight: 1 };
    if (Object.hasOwn(grow, event.key)) {
      event.preventDefault();
      resize(currentSize() + direction * grow[event.key] * KEYBOARD_STEP);
    } else if (event.key === "Home") {
      applySize({ handle, target, property, size: defaultSize(), minimum, maximum, storageKey: null });
      forgetSize(storageKey);
    }
  });
  handle.addEventListener("dblclick", () => {
    applySize({ handle, target, property, size: defaultSize(), minimum, maximum, storageKey: null });
    forgetSize(storageKey);
  });
  // A hidden part measures 0: its size is left alone until it shows again.
  window.addEventListener("resize", () => {
    if (currentSize() > 0) {
      applySize({ handle, target, property, size: currentSize(), minimum, maximum, storageKey: null });
    }
  });
}

function applySize({ handle, target, property, size, minimum, maximum, storageKey }) {
  const kept = Math.round(Math.max(minimum(), Math.min(maximum(), size)));
  target.style[property] = `${kept}px`;
  handle.setAttribute("aria-valuenow", String(kept));
  handle.setAttribute("aria-valuemin", String(Math.round(minimum())));
  handle.setAttribute("aria-valuemax", String(Math.round(maximum())));
  if (storageKey === null) {
    return;
  }
  try {
    localStorage.setItem(storageKey, String(kept));
  } catch {
    // Storage can be off (private mode): the size then lasts only this visit.
  }
}

function forgetSize(storageKey) {
  try {
    localStorage.removeItem(storageKey);
  } catch {
    // Nothing kept: nothing to forget.
  }
}

function savedSize(storageKey) {
  try {
    const saved = Number(localStorage.getItem(storageKey));
    return Number.isFinite(saved) && saved > 0 ? saved : null;
  } catch {
    return null;
  }
}
