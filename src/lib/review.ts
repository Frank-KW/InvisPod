export type ReviewStatus = "ok" | "watch" | "alert";
export type ReviewFilter = "all" | "weak" | "fair";

export type ReviewableItem = {
  id: string;
  name: string;
  username: string;
  category: string;
  groupId: string | null;
  updatedAt: string;
  strength: number;
  status: ReviewStatus;
  passwordRevision: number;
  reviewedPasswordRevision: number | null;
};

export const needsReview = (item: ReviewableItem) =>
  item.status !== "ok" && item.reviewedPasswordRevision !== item.passwordRevision;

export const sortReviewItems = <T extends ReviewableItem>(items: T[]) =>
  [...items].sort((left, right) => {
    const priority = (status: ReviewStatus) => (status === "alert" ? 0 : status === "watch" ? 1 : 2);
    return (
      priority(left.status) - priority(right.status) ||
      left.strength - right.strength ||
      new Date(left.updatedAt).getTime() - new Date(right.updatedAt).getTime() ||
      left.name.localeCompare(right.name)
    );
  });

export const matchesReviewFilter = (item: ReviewableItem, filter: ReviewFilter) =>
  filter === "all" || (filter === "weak" && item.status === "alert") || (filter === "fair" && item.status === "watch");

