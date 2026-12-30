import test from "node:test";
import assert from "node:assert/strict";
import { createI18n } from "../src/i18n.js";

test("translations update text and accessibility attributes without replacing controls", () => {
  const text = { nodeValue: " GRAVES " };
  const attribute = {
    values: { title: "Ativar reverb" },
    getAttribute(name) { return this.values[name] ?? null; },
    setAttribute(name, value) { this.values[name] = value; },
  };
  globalThis.NodeFilter = { SHOW_TEXT: 4 };
  globalThis.document = {
    documentElement: { lang: "" },
    createTreeWalker() {
      let visited = false;
      return {
        currentNode: text,
        nextNode() {
          if (visited) return false;
          visited = true;
          return true;
        },
      };
    },
  };
  const root = { querySelectorAll: () => [attribute] };
  const i18n = createI18n(root, "pt-BR");
  i18n.apply("en");
  assert.equal(document.documentElement.lang, "en");
  assert.equal(text.nodeValue, " BASS ");
  assert.equal(attribute.values.title, "Enable reverb");
  assert.equal(i18n.t("presetLoaded", { name: "Lead" }), "Preset “Lead” loaded.");
  assert.equal(i18n.deviceCount(1, 2), "1 input and 2 outputs available.");
  assert.equal(i18n.deviceName("Scarlett • Canal 2"), "Scarlett • Channel 2");
  i18n.apply("pt-BR");
  assert.equal(document.documentElement.lang, "pt-BR");
  assert.equal(text.nodeValue, " GRAVES ");
  assert.equal(attribute.values.title, "Ativar reverb");
  assert.match(i18n.error("Could not start output stream: disconnected"), /Não foi possível iniciar a saída: disconnected/);
  assert.equal(i18n.deviceCount(1, 2), "1 entrada e 2 saídas disponíveis.");
});
