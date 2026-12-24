import { asked, expect, test } from "./app";

test("every page opens from the navigation", async ({ app }) => {
  const sidebar = app.locator(".sidebar");
  for (const name of ["Search", "Library", "Queue", "Home"]) {
    await sidebar.getByRole("button", { name, exact: true }).click();
    await expect(sidebar.getByRole("button", { name, exact: true })).toHaveAttribute(
      "aria-current",
      "page",
    );
  }
  await sidebar.getByRole("button", { name: "Road trip" }).click();
  await expect(app.getByRole("heading", { level: 1, name: "Road trip" })).toBeVisible();
});

test("the player comes up from the bottom, changes tab and leaves", async ({ app }) => {
  await app.locator(".player-bar").getByRole("button", { name: "Open the player" }).first().click();
  const player = app.getByRole("dialog", { name: "Open the player" });
  await expect(player.getByText("A line of the sample")).toBeVisible();
  await player.getByRole("button", { name: "Queue" }).click();
  await player.getByRole("button", { name: /Third song/ }).click();
  expect(await asked(app, "jump")).toEqual([{ index: 2 }]);
  await app.keyboard.press("Escape");
  await expect(player).toHaveCount(0);
});

test("a track's menu adds it to a playlist from its submenu", async ({ app }) => {
  await app.locator(".sidebar").getByRole("button", { name: "Queue", exact: true }).click();
  await app.locator(".track").filter({ hasText: "Third song" }).click({ button: "right" });
  await app.getByRole("button", { name: "Add to a playlist" }).click();
  await app
    .getByRole("group", { name: "Add to a playlist" })
    .getByRole("button", { name: "Road trip" })
    .click();
  const [added] = await asked(app, "add_to_playlist");
  expect(added).toMatchObject({ id: "road", track: { id: "3" } });
});

test("a search asks each service that can be searched", async ({ app }) => {
  await app.locator(".sidebar").getByRole("button", { name: "Search", exact: true }).click();
  await app.getByRole("searchbox").fill("song");
  await expect
    .poll(async () => (await asked(app, "search")).map((a) => a.provider))
    .toEqual(["ytmusic", "deezer"]);
});

test("a setting is saved and kept from one page to the next", async ({ app }) => {
  await app.getByRole("button", { name: "Settings" }).click();
  await app.getByRole("button", { name: "Notifications", exact: true }).click();
  const quiet = app.getByRole("switch", { name: /Do not disturb/ });
  await quiet.click();
  await expect.poll(async () => (await asked(app, "set_settings")).length).toBe(1);
  await app.locator(".sidebar").getByRole("button", { name: "Home", exact: true }).click();
  await app.getByRole("button", { name: "Settings" }).click();
  await app.getByRole("button", { name: "Notifications", exact: true }).click();
  await expect(quiet).toBeChecked();
});
