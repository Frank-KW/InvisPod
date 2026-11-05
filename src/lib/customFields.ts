export type CustomField = {
  id: string;
  label: string;
  value: string;
};

export const MAX_CUSTOM_FIELD_LABEL_LENGTH = 512;
export const MAX_CUSTOM_FIELD_VALUE_LENGTH = 4096;
const MAX_CUSTOM_FIELD_ID_LENGTH = 128;
const UNNAMED_FIELD_LABEL = "Other";

export const createCustomField = (label = ""): CustomField => {
  const bytes = new Uint8Array(9);
  crypto.getRandomValues(bytes);
  const suffix = Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
  return { id: `field-${suffix}`, label, value: "" };
};

// The editor binds to these copies, so an abandoned edit never touches the saved item.
export const cloneCustomFields = (fields: CustomField[]) => fields.map((field) => ({ ...field }));

// A row with no value holds nothing to keep; a value with no label must not be lost.
export const normalizeCustomFields = (fields: CustomField[]): CustomField[] =>
  fields
    .map((field) => ({ id: field.id, label: field.label.trim(), value: field.value.trim() }))
    .filter((field) => field.value)
    .map((field) => ({ ...field, label: field.label || UNNAMED_FIELD_LABEL }));

export const customFieldsMatch = (fields: CustomField[], term: string) =>
  fields.some((field) => field.label.toLowerCase().includes(term) || field.value.toLowerCase().includes(term));

const isFilledWithin = (value: unknown, maxLength: number) =>
  typeof value === "string" && value.length <= maxLength && value.trim().length > 0;

export const isValidCustomFields = (value: unknown): value is CustomField[] => {
  if (!Array.isArray(value)) return false;
  const ids = new Set<string>();
  for (const field of value as CustomField[]) {
    if (
      !field ||
      !isFilledWithin(field.id, MAX_CUSTOM_FIELD_ID_LENGTH) ||
      !isFilledWithin(field.label, MAX_CUSTOM_FIELD_LABEL_LENGTH) ||
      !isFilledWithin(field.value, MAX_CUSTOM_FIELD_VALUE_LENGTH) ||
      ids.has(field.id)
    ) {
      return false;
    }
    ids.add(field.id);
  }
  return true;
};
