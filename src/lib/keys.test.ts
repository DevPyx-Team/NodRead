import assert from "node:assert/strict";
import { test } from "node:test";

import { comboFromEvent, keyCaps, matches } from "./keys.ts";

function key(code: string, modifiers: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) {
  return { code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...modifiers } as KeyboardEvent;
}

test("events become the shared text format, modifiers in a fixed order", () => {
  assert.equal(comboFromEvent(key("KeyP", { metaKey: true, altKey: true })), "Alt+Super+P");
  assert.equal(comboFromEvent(key("ArrowRight")), "ArrowRight");
  assert.equal(comboFromEvent(key("Comma", { metaKey: true })), "Super+Comma");
  assert.equal(comboFromEvent(key("Digit3", { ctrlKey: true, shiftKey: true })), "Control+Shift+3");
});

test("a lone modifier is not a combination", () => {
  assert.equal(comboFromEvent(key("ShiftLeft", { shiftKey: true })), null);
  assert.equal(comboFromEvent(key("MetaLeft", { metaKey: true })), null);
});

test("key caps show symbols", () => {
  const caps = keyCaps("Alt+Super+ArrowRight");
  assert.equal(caps.length, 3);
  assert.equal(caps[2], "→");
});

test("matching compares the whole combination", () => {
  assert.ok(matches(key("KeyR", { altKey: true, metaKey: true }), "Alt+Super+R"));
  assert.ok(!matches(key("KeyR", { altKey: true }), "Alt+Super+R"));
  assert.ok(!matches(key("KeyR"), ""));
});
