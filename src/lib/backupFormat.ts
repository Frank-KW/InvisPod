export type BackupKind = "encrypted" | "legacy-plaintext";

export const detectBackupKind = (raw: string): BackupKind => {
  try {
    const value = JSON.parse(raw) as unknown;
    if (
      typeof value === "object" &&
      value !== null &&
      "version" in value &&
      (value as { version?: unknown }).version === 1
    ) {
      return "legacy-plaintext";
    }
  } catch {
    // Native validation returns the useful malformed-file error.
  }
  return "encrypted";
};
