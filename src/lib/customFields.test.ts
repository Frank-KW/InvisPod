import { describe, expect, it } from "vitest";
import {
  cloneCustomFields,
  createCustomField,
  customFieldsMatch,
  isValidCustomFields,
  normalizeCustomFields
} from "./customFields";

const phone = { id: "f1", label: "Phone", value: "+44 7700 900000" };

describe("custom fields", () => {
  it("gives every new field its own ID", () => {
    expect(createCustomField("Email").label).toBe("Email");
    expect(createCustomField().id).not.toBe(createCustomField().id);
  });

  it("keeps edits away from the saved fields until they are saved", () => {
    const saved = [phone];
    const draft = cloneCustomFields(saved);
    draft[0].value = "changed";
    expect(saved[0].value).toBe("+44 7700 900000");
  });

  it("trims rows, drops rows with no value and keeps values with no label", () => {
    expect(
      normalizeCustomFields([
        { id: "a", label: " Phone ", value: " 123 " },
        { id: "b", label: "Email", value: "   " },
        { id: "c", label: "", value: "kept" }
      ])
    ).toEqual([
      { id: "a", label: "Phone", value: "123" },
      { id: "c", label: "Other", value: "kept" }
    ]);
  });

  it("finds a term in a label or a value", () => {
    expect(customFieldsMatch([phone], "phone")).toBe(true);
    expect(customFieldsMatch([phone], "7700")).toBe(true);
    expect(customFieldsMatch([phone], "email")).toBe(false);
  });

  it("allows repeated labels and any number of fields", () => {
    const fields = Array.from({ length: 500 }, (_, index) => ({ ...phone, id: `f${index}` }));
    expect(isValidCustomFields(fields)).toBe(true);
    expect(isValidCustomFields([])).toBe(true);
  });

  it("rejects malformed fields", () => {
    expect(isValidCustomFields(undefined)).toBe(false);
    expect(isValidCustomFields([null])).toBe(false);
    expect(isValidCustomFields([phone, phone])).toBe(false);
    expect(isValidCustomFields([{ ...phone, label: " " }])).toBe(false);
    expect(isValidCustomFields([{ ...phone, value: "" }])).toBe(false);
    expect(isValidCustomFields([{ ...phone, value: "x".repeat(4097) }])).toBe(false);
  });
});
