import { describe, expect, it } from "vitest";
import { matchesReviewFilter, needsReview, sortReviewItems, type ReviewableItem } from "./review";

const item = (overrides: Partial<ReviewableItem> = {}): ReviewableItem => ({
  id: "item-1",
  name: "Example",
  username: "person@example.com",
  category: "Login",
  groupId: null,
  updatedAt: "2026-09-12T00:00:00Z",
  strength: 55,
  status: "watch",
  passwordRevision: 1,
  reviewedPasswordRevision: null,
  ...overrides
});

describe("review queue", () => {
  it("requires review only for unresolved weak or fair revisions", () => {
    expect(needsReview(item())).toBe(true);
    expect(needsReview(item({ reviewedPasswordRevision: 1 }))).toBe(false);
    expect(needsReview(item({ status: "ok" }))).toBe(false);
    expect(needsReview(item({ passwordRevision: 2, reviewedPasswordRevision: 1 }))).toBe(true);
  });

  it("orders weak items before fair items, then by score, age, and name", () => {
    const ordered = sortReviewItems([
      item({ id: "fair", status: "watch", strength: 55 }),
      item({ id: "newer", name: "Zulu", status: "alert", strength: 33, updatedAt: "2026-09-13T00:00:00Z" }),
      item({ id: "alpha", name: "Alpha", status: "alert", strength: 33, updatedAt: "2026-09-12T00:00:00Z" }),
      item({ id: "weakest", status: "alert", strength: 11 })
    ]);
    expect(ordered.map(({ id }) => id)).toEqual(["weakest", "alpha", "newer", "fair"]);
  });

  it("maps the weak and fair filters to existing status bands", () => {
    expect(matchesReviewFilter(item({ status: "alert" }), "weak")).toBe(true);
    expect(matchesReviewFilter(item({ status: "watch" }), "weak")).toBe(false);
    expect(matchesReviewFilter(item({ status: "watch" }), "fair")).toBe(true);
    expect(matchesReviewFilter(item({ status: "alert" }), "all")).toBe(true);
  });
});
