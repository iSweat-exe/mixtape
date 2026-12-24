import { expect, test } from "bun:test";
import { largeArtwork } from "./artwork";

import { track } from "../test/fakeApi";
import { accentFrom, inkOn } from "./color";
import { duration } from "./format";
import { allLiked, collections } from "./tracks";

test("durations", () => {
  expect(duration(null)).toBe("-");
  expect(duration(185_000)).toBe("3:05");
  expect(duration(3_727_000)).toBe("1:02:07");
});

const detail = (id: string) => ({
  track: track(id),
  album: "Discovery",
  albumId: "al1",
  artistId: "ar1",
});

test("liked tracks of the device and of the account are not repeated", () => {
  expect(allLiked([track("a")], [detail("a"), detail("b")]).map((t) => t.id)).toEqual(["a", "b"]);
});

test("liked tracks group by album and by artist", () => {
  const account = [detail("a"), detail("b")];
  const liked = allLiked([], account);
  expect(collections("album", liked, account)).toEqual([
    { name: "Discovery", id: "al1", image: null, cover: null, count: 2 },
  ]);
  expect(collections("artist", liked, account)[0]).toMatchObject({ name: "Artist", id: "ar1" });
});

test("the accent is the most vivid colour, bright enough to read", () => {
  expect(accentFrom([10, 10, 10, 255, 100, 0, 0, 255])).toBe("rgb(200, 0, 0)");
  expect(accentFrom([128, 128, 128, 255])).toBeNull();
});

test("the ink on the accent stays readable", () => {
  expect(inkOn("rgb(240, 200, 60)")).toBe("#14100a");
  expect(inkOn("rgb(40, 20, 200)")).toBe("#ffffff");
});

test("asks each service for a large picture, and keeps the given one as the last resort", () => {
  const google = "https://lh3.googleusercontent.com/abc=w120-h120-l90-rj";
  expect(largeArtwork(google)).toEqual([google.replace("w120-h120", "w1440-h1440"), google]);
  const video = "https://i.ytimg.com/vi/xyz/hqdefault.jpg?sqp=1";
  expect(largeArtwork(video)).toEqual([
    "https://i.ytimg.com/vi/xyz/maxresdefault.jpg",
    "https://i.ytimg.com/vi/xyz/hq720.jpg",
    video,
  ]);
  const deezer = "https://cdn-images.dzcdn.net/images/cover/h/500x500-000000-80-0-0.jpg";
  expect(largeArtwork(deezer)[0]).toContain("/1000x1000-000000");
  const soundcloud = "https://i1.sndcdn.com/artworks-abc-t500x500.jpg";
  expect(largeArtwork(soundcloud)[0]).toBe("https://i1.sndcdn.com/artworks-abc-original.jpg");
  expect(largeArtwork("asset://localhost/a.png")).toEqual(["asset://localhost/a.png"]);
});
