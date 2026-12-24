// The first launch, on a phone: a name, the services, then the application.
import { expect, test } from "./app";

test("the first launch asks for a name, then offers the services", async ({ app }) => {
  await app.setViewportSize({ width: 360, height: 640 });
  // Read by the pretended application when the page loads again.
  await app.evaluate(() => sessionStorage.setItem("first-run", "true"));
  await app.reload();
  await app.getByRole("textbox", { name: "Name" }).fill("Sam");
  await app.getByRole("button", { name: "Continue" }).click();
  await expect(app.getByRole("button", { name: "Sign in with Google" })).toBeVisible();
  await app.getByRole("button", { name: "Start listening" }).click();
  await expect(app.locator(".bottom-nav")).toBeVisible();
});
