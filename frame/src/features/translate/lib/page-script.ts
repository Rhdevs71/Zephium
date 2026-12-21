// The page-world script for one translation episode. It runs only after
// the person accepts the offer; the engine injects it into the committed
// document and the results return through the same bounded channel the
// element picker uses. Originals are kept in a WeakMap-free registry so
// "show original" restores the exact text nodes.

export const COLLECT_SCRIPT = `(() => {
  const skip = new Set(["SCRIPT","STYLE","NOSCRIPT","TEXTAREA","INPUT","SELECT","CODE","PRE"]);
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      const parent = node.parentElement;
      if (!parent || skip.has(parent.tagName) || parent.isContentEditable) return NodeFilter.FILTER_REJECT;
      return node.nodeValue.trim().length >= 2 ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
    }
  });
  const segments = [];
  const nodes = [];
  let node;
  while ((node = walker.nextNode()) && segments.length < 200) {
    segments.push({ id: segments.length, text: node.nodeValue.trim().slice(0, 480) });
    nodes.push(node);
  }
  window.__zephiumTranslate = { nodes, originals: nodes.map((n) => n.nodeValue) };
  return {
    declared: document.documentElement.lang || null,
    sample: document.body.innerText.slice(0, 4000),
    segments
  };
})()`;

export function applyScript(translations: ReadonlyMap<number, string>): string {
  const entries = JSON.stringify([...translations.entries()]);
  return `(() => {
    const state = window.__zephiumTranslate;
    if (!state) return false;
    for (const [id, text] of ${entries}) {
      const node = state.nodes[id];
      if (node) node.nodeValue = text;
    }
    document.documentElement.dataset.zephiumTranslated = "true";
    return true;
  })()`;
}

export const RESTORE_SCRIPT = `(() => {
  const state = window.__zephiumTranslate;
  if (!state) return false;
  state.nodes.forEach((node, i) => { node.nodeValue = state.originals[i]; });
  delete document.documentElement.dataset.zephiumTranslated;
  return true;
})()`;
