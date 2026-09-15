import { describe, expect, it } from "vitest";

import { detectBackupKind } from "./backupFormat";

describe("detectBackupKind", () => {
  it("recognizes a legacy version-1 plaintext export", () => {
    expect(detectBackupKind('{"version":1,"groups":[],"items":[]}')).toBe("legacy-plaintext");
  });

  it("leaves encrypted Keeper containers on the encrypted path", () => {
    expect(
      detectBackupKind(
        '{"version":2,"kdf":"argon2id","salt":"salt","nonce":"nonce","ciphertext":"ciphertext"}'
      )
    ).toBe("encrypted");
  });

  it("lets native validation reject malformed JSON", () => {
    expect(detectBackupKind("not-json")).toBe("encrypted");
  });
});
