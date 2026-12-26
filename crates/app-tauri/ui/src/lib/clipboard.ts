/**
 * Copies a text that takes a moment to come, such as a link being made. WebKit (macOS, iPhone)
 * only lets a page copy during a click: it is given the promise at once, not the text later.
 */
export async function copyWhenReady(text: Promise<string>): Promise<void> {
  const { clipboard } = navigator;
  if (clipboard?.write && typeof ClipboardItem !== "undefined") {
    const blob = text.then((value) => new Blob([value], { type: "text/plain" }));
    // A failure is reported below, by the text itself.
    blob.catch(() => {});
    try {
      await clipboard.write([new ClipboardItem({ "text/plain": blob })]);
      return;
    } catch {
      // A webview without this way of copying: the plain one is tried.
    }
  }
  await clipboard?.writeText(await text);
}
