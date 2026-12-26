import { afterEach, beforeEach, expect, test } from "bun:test";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";

import { App } from "./App";
import { type Fake, fakeApi, track } from "./test/fakeApi";

beforeEach(() => localStorage.setItem("language", "en"));
afterEach(() => {
  cleanup();
  localStorage.clear();
});

async function open(fake: Fake) {
  render(<App api={fake.api} />);
  await screen.findByRole("navigation", { name: "Navigation", hidden: false }).catch(() => null);
  return screen;
}

function goTo(page: string) {
  fireEvent.click(screen.getAllByRole("button", { name: page })[0] as HTMLElement);
}

test("several profiles ask who is listening before anything is read", async () => {
  const fake = fakeApi({ profiles: 2 });
  render(<App api={fake.api} />);
  fireEvent.click(await screen.findByRole("button", { name: /User 1/ }));
  await screen.findByRole("heading", { name: /User 1/ });
  expect(fake.calls).toContainEqual(["openProfile", "p1"]);
});

test("a search plays the list from the chosen track", async () => {
  const fake = fakeApi({ search: [track("a"), track("b")] });
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Search");
  fireEvent.change(screen.getByRole("searchbox"), { target: { value: "daft" } });
  fireEvent.click(await screen.findByRole("button", { name: /^Title b/ }, { timeout: 2000 }));
  expect(fake.calls).toContainEqual(["playList", [track("a"), track("b")], 1]);
});

test("the player bar follows the playback state", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByText("Nothing is playing");
  act(() => fake.emit({ queue: [track("a")], current: 0, playing: true, durationMs: 185_000 }));
  const bar = screen.getAllByText("Title a")[0]?.closest("footer") as HTMLElement;
  fireEvent.click(within(bar).getByRole("button", { name: "Pause" }));
  expect(fake.calls).toContainEqual(["toggle"]);
  expect(within(bar).getByText("3:05")).toBeDefined();
});

test("the queue page removes an upcoming track by its place in the queue", async () => {
  const fake = fakeApi({ state: { queue: [track("a"), track("b")], current: 0 } });
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Queue");
  fireEvent.click(screen.getByRole("button", { name: "Remove from queue", hidden: true }));
  expect(fake.calls).toContainEqual(["remove", 1]);
});

test("a settings change is saved", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Settings");
  fireEvent.click(screen.getByRole("switch", { name: "Reduce motion" }));
  // Written once the change settles.
  await waitFor(() => {
    const saved = fake.calls.find(([name]) => name === "setSettings");
    expect(saved?.[1]).toMatchObject({ appearance: { reduce_motion: true } });
  });
});

test("coming back to a page shows it at once, without asking again", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  await waitFor(() => expect(fake.calls).toContainEqual(["home", null]));
  goTo("Queue");
  goTo("Home");
  expect(screen.queryByText("Loading…")).toBeNull();
  expect(fake.calls.filter(([name]) => name === "home")).toHaveLength(1);
});

test("the volume keeps the value being dragged", async () => {
  const fake = fakeApi();
  await open(fake);
  const slider = await screen.findByRole("slider", { name: "Volume" });
  fireEvent.change(slider, { target: { value: "0.4" } });
  // A state sent before the change was applied does not move the thumb back.
  act(() => fake.emit({ volume: 0.9 }));
  expect((slider as HTMLInputElement).value).toBe("0.4");
  expect(fake.calls).toContainEqual(["setVolume", 0.4]);
});

test("a profile is deleted only once the question is answered yes", async () => {
  for (const confirms of [false, true]) {
    const fake = fakeApi({ profiles: 2 });
    const view = render(<App api={fake.api} />);
    fireEvent.click(await screen.findByRole("button", { name: "Manage profiles" }));
    fireEvent.click(screen.getByRole("button", { name: "Delete the profile User 1" }));
    const question = await screen.findByRole("dialog", { name: "Delete" });
    const answer = confirms ? "Delete" : "Cancel";
    fireEvent.click(within(question).getByRole("button", { name: answer, hidden: true }));
    await act(() => Promise.resolve());
    expect(fake.calls.some(([name]) => name === "removeProfile")).toBe(confirms);
    view.unmount();
  }
});

test("the player opens over the page with the lyrics, and closes on Escape", async () => {
  const fake = fakeApi({ state: { queue: [track("a"), track("b")], current: 0 } });
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  fireEvent.click(
    (await screen.findAllByRole("button", { name: "Open the player" }))[0] as HTMLElement,
  );
  const player = screen.getByRole("dialog", { name: "Open the player" });
  await within(player).findByText("No lyrics found");
  fireEvent.click(within(player).getByRole("button", { name: "Queue" }));
  fireEvent.click(within(player).getByRole("button", { name: /Title b/ }));
  expect(fake.calls).toContainEqual(["jump", 1]);
  fireEvent.keyDown(window, { key: "Escape" });
  // It slides away first, out of reach.
  expect(player.hasAttribute("inert")).toBe(true);
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "Open the player" })).toBeNull());
});

test("the web view's own menu only opens on text fields", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  expect(fireEvent.contextMenu(screen.getByRole("heading", { level: 1 }))).toBe(false);
  goTo("Search");
  expect(fireEvent.contextMenu(screen.getByRole("searchbox"))).toBe(true);
});

test("the play button of a card plays without opening it", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Library");
  fireEvent.click(await screen.findByRole("button", { name: "Play Liked songs" }));
  expect(screen.getByRole("heading", { level: 1, name: "Library" })).toBeDefined();
});

test("the menu of a track depends on where it is opened", async () => {
  const fake = fakeApi({ state: { queue: [track("a"), track("b")], current: 0 } });
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  // In the bar: the track being played is not offered to be played again.
  const menu = (name: string) =>
    document.querySelector<HTMLElement>(`.menu[aria-label="${name}"]`) as HTMLElement;
  const bar = menu("More for Title a");
  expect(within(bar).queryByRole("button", { name: "Play", hidden: true })).toBeNull();
  within(bar).getByRole("button", { name: "Open the player", hidden: true });
  goTo("Queue");
  const row = menu("More for Title b");
  within(row).getByRole("button", { name: "Remove from queue", hidden: true });
  fireEvent.click(within(row).getByRole("button", { name: "Play", hidden: true }));
  expect(fake.calls).toContainEqual(["jump", 1]);
});

test("the queue is reordered from the handle of a line", async () => {
  const fake = fakeApi({ state: { queue: [track("a"), track("b"), track("c")], current: 0 } });
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Queue");
  const handle = screen.getByRole("button", { name: "Move Title b", hidden: true });
  fireEvent.keyDown(handle, { key: "ArrowDown" });
  expect(fake.calls).toContainEqual(["move", 1, 2]);
});

test("what happens in a shared playlist reaches the system and the settings", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  act(() => fake.tell({ kind: "joined", name: "Lea", playlist: "Road trip" }));
  const title = "Lea joined \u201CRoad trip\u201D";
  await waitFor(() =>
    expect(fake.calls).toContainEqual(["notify", title, "Open the playlist to listen together."]),
  );
});

test("SoundCloud is set up from the accounts", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  fireEvent.click(screen.getAllByRole("button", { name: "Settings" })[0] as HTMLElement);
  fireEvent.click(screen.getByRole("button", { name: "Accounts" }));
  fireEvent.click(screen.getByRole("button", { name: "Access" }));
  fireEvent.click(screen.getByText("Website client ID (unofficial)"));
  fireEvent.change(screen.getByRole("textbox", { name: "Client ID" }), {
    target: { value: " abc " },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("Saved, and it works: 5 tracks found.");
  expect(fake.calls).toContainEqual([
    "setSoundcloud",
    { mode: "web-client-id", client_id: "abc" },
    "",
  ]);
});

async function accounts(fake: Fake) {
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  fireEvent.click(screen.getAllByRole("button", { name: "Settings" })[0] as HTMLElement);
  fireEvent.click(screen.getByRole("button", { name: "Accounts" }));
}

test("Spotify signs in with the person's own application", async () => {
  const fake = fakeApi();
  await accounts(fake);
  fireEvent.change(screen.getByRole("textbox", { name: "Spotify Client ID" }), {
    target: { value: " app " },
  });
  fireEvent.click(screen.getByRole("button", { name: "Sign in to Spotify" }));
  await waitFor(() => expect(fake.calls).toContainEqual(["spotifySignIn", "official", "app"]));
});

test("Last.fm is connected from the accounts", async () => {
  const fake = fakeApi();
  await accounts(fake);
  const fill = (label: string, value: string) =>
    fireEvent.change(screen.getByLabelText(label), { target: { value } });
  fill("API key", "key");
  fill("Shared secret", "secret");
  fill("Username", "sam");
  fill("Password", "pass");
  fireEvent.click(screen.getByRole("button", { name: "Connect to Last.fm" }));
  await waitFor(() =>
    expect(fake.calls).toContainEqual(["lastfmConnect", "key", "secret", "sam", "pass"]),
  );
});

test("a Spotify playlist is added to the import by its link", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Library");
  fireEvent.click(screen.getByRole("button", { name: "Import from Spotify" }));
  const link = "https://open.spotify.com/playlist/abc";
  fireEvent.change(await screen.findByRole("textbox", { name: "Spotify playlist link" }), {
    target: { value: link },
  });
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
  await waitFor(() => expect(fake.calls).toContainEqual(["addLink", link]));
});

test("a listening session is started from the navigation", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Listen together");
  fireEvent.click(await screen.findByRole("button", { name: "Start" }));
  expect(fake.calls).toContainEqual(["listenStart", "Listening session", true, []]);
});

async function openProfileSettings(fake: Fake) {
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Settings");
  goTo("Profile");
}

test("a phone is added once its number is accepted", async () => {
  const fake = fakeApi();
  await openProfileSettings(fake);
  fireEvent.click(screen.getByRole("button", { name: "Show the code" }));
  expect(await screen.findByRole("img", { name: "Pairing QR code" })).toBeDefined();
  await screen.findByText("123 456", undefined, { timeout: 2000 });
  fireEvent.click(screen.getByRole("button", { name: "Accept" }));
  expect(fake.calls).toContainEqual(["pairingAnswer", true]);
});

test("a phone takes the profile of a computer from its pasted code", async () => {
  const fake = fakeApi();
  await openProfileSettings(fake);
  fireEvent.click(screen.getByRole("button", { name: "Take over my profile" }));
  fireEvent.click(screen.getByRole("button", { name: /No camera/ }));
  fireEvent.change(screen.getByRole("textbox", { name: "Or paste the text of the code" }), {
    target: { value: "mixtape://pair/abc" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Connect" }));
  // Taking over replaces who this phone is: that is asked first.
  const question = await screen.findByRole("dialog", { name: "Continue" });
  fireEvent.click(within(question).getByRole("button", { name: "Continue", hidden: true }));
  await waitFor(() => expect(fake.calls).toContainEqual(["pairingReceive", "mixtape://pair/abc"]));
});

test("an episode shows where it was left, and music shows nothing", async () => {
  const at = { positionMs: 600_000, durationMs: 1_800_000, done: false };
  const fake = fakeApi({
    state: { queue: [track("half"), track("song"), track("over")], current: 1 },
    episodes: [
      { ...at, key: "ytmusic:half" },
      { ...at, key: "ytmusic:over", done: true },
    ],
  });
  fake.api.library.likes = () => Promise.resolve([track("half"), track("song"), track("over")]);
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Library");
  fireEvent.click(await screen.findByRole("button", { name: "Liked songs" }));
  await screen.findAllByText("Title half");
  const row = (title: string) =>
    screen.getAllByRole("listitem").find((item) => item.textContent.includes(title));
  await waitFor(() => expect(row("Title half")?.textContent).toContain("20 min left"));
  expect(row("Title over")?.textContent).toContain("Played");
  expect(row("Title song")?.textContent).not.toContain("·");
});

test("likes that come from another device are shown at once", async () => {
  const fake = fakeApi();
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Library");
  fireEvent.click(await screen.findByRole("button", { name: "Liked songs" }));
  expect(screen.queryByText("Title from-phone")).toBeNull();
  fake.api.library.likes = () => Promise.resolve([track("from-phone")]);
  act(() => fake.receive());
  await screen.findAllByText("Title from-phone");
});

test("the profile page lists my devices and syncs them on request", async () => {
  const syncedAt = Date.now() - 5 * 60_000;
  const fake = fakeApi({ devices: [{ id: "d", system: "android", syncedAt }] });
  await open(fake);
  await screen.findByRole("heading", { level: 1 });
  goTo("Settings");
  fireEvent.click((await screen.findAllByRole("button", { name: "Profile" }))[0] as HTMLElement);
  await screen.findByText("Android");
  expect(screen.getByText("Synced 5 minutes ago")).toBeDefined();
  fireEvent.click(screen.getByRole("button", { name: "Sync now" }));
  await waitFor(() => expect(fake.calls).toContainEqual(["syncDevices"]));
});
