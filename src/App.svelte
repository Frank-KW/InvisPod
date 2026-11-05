<script lang="ts">
  import { onMount, onDestroy, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { clear as clearClipboard, readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { zxcvbn, zxcvbnOptions } from "@zxcvbn-ts/core";
  import * as zxcvbnCommonPackage from "@zxcvbn-ts/language-common";
  import LifecycleShield from "./lib/LifecycleShield.svelte";
  import LockScreen from "./lib/LockScreen.svelte";
  import SecurityCurtain from "./lib/SecurityCurtain.svelte";
  import BrandMark from "./lib/BrandMark.svelte";
  import CustomFieldsEditor from "./lib/CustomFieldsEditor.svelte";
  import CustomFieldsList from "./lib/CustomFieldsList.svelte";
  import { detectBackupKind, type BackupKind } from "./lib/backupFormat";
  import {
    cloneCustomFields,
    customFieldsMatch,
    isValidCustomFields,
    normalizeCustomFields,
    type CustomField
  } from "./lib/customFields";
  import { matchesReviewFilter, needsReview, sortReviewItems, type ReviewFilter } from "./lib/review";
  import { VaultSaveQueue, type SavePhase, type SaveState } from "./lib/vaultSaveQueue";

  zxcvbnOptions.setOptions({
    dictionary: { ...(zxcvbnCommonPackage.dictionary ?? {}) },
    graphs: zxcvbnCommonPackage.adjacencyGraphs
  });

  type Status = "ok" | "watch" | "alert";
  type Section = "main" | "passwords" | "review" | "groups" | "settings";
  type SortKey = "created-desc" | "created-asc" | "updated-desc" | "name-asc" | "strength-desc" | "category-asc";
  type GroupMode = "flat" | "grouped";
  type GeneratorMode = "with-symbols" | "letters-numbers";
  type VaultStatus = "loading" | "needs-create" | "locked" | "unlocked";
  type BackupPreview = { groupCount: number; itemCount: number };
  type LifecycleLockEvent = { reason: string };

  type VaultGroup = {
    id: string;
    name: string;
    description: string;
    createdAt: string;
  };

  type VaultItem = {
    id: string;
    name: string;
    username: string;
    password: string;
    category: string;
    groupId: string | null;
    createdAt: string;
    updatedAt: string;
    strength: number;
    status: Status;
    passwordRevision: number;
    reviewedPasswordRevision: number | null;
    customFields: CustomField[];
  };

  type AppSettings = {
    defaultGeneratorLength: number;
    autoCopyGeneratedPasswords: boolean;
    confirmBeforeDelete: boolean;
    revealSelectedPasswordsByDefault: boolean;
    showStrengthFeedback: boolean;
    backupFilePrefix: string;
    autoLockMinutes: number;
  };

  // Preserve the original keys so upgrades keep each user's local preferences.
  const STORAGE_KEY_SETTINGS = "keeper.settings.v1";
  const STORAGE_KEY_SIDEBAR = "keeper.sidebar.collapsed";
  // The pre-rebrand default; treat it as unset so it follows the current default.
  const LEGACY_BACKUP_FILE_PREFIX = "keeper-backup";
  const VAULT_PAYLOAD_VERSION = 5;
  const MAX_PASSWORD_REVISION = 0xffffffff;
  const MAX_BACKUP_FILE_BYTES = 16 * 1024 * 1024;
  const APP_VERSION = "0.2.0";
  const PRIVACY_POLICY_URL = "https://frank-kw.github.io/InvisPod/privacy/";
  const SUPPORT_URL = "https://frank-kw.github.io/InvisPod/support/";
  const SUPPORT_EMAIL_URL = "mailto:frank.wong@cambtic.com";
  const symbols = "!@#$%^&*-_=+?";

  const initialGroups: VaultGroup[] = [];
  const initialItems: VaultItem[] = [];

  const initialSettings: AppSettings = {
    defaultGeneratorLength: 18,
    autoCopyGeneratedPasswords: false,
    confirmBeforeDelete: true,
    revealSelectedPasswordsByDefault: false,
    showStrengthFeedback: true,
    backupFilePrefix: "invispod-backup",
    autoLockMinutes: 5
  };

  const cloneGroups = () => initialGroups.map((group) => ({ ...group }));
  const cloneItems = () => initialItems.map((item) => ({ ...item }));
  const cloneSettings = () => ({ ...initialSettings });

  const createId = (prefix: string) => {
    const bytes = new Uint8Array(9);
    crypto.getRandomValues(bytes);
    let suffix = "";
    for (const byte of bytes) {
      suffix += byte.toString(36).padStart(2, "0");
    }
    return `${prefix}-${suffix.slice(0, 12)}`;
  };

  const formatDate = (value: string) =>
    new Date(value).toLocaleDateString("en-US", {
      month: "short",
      day: "numeric",
      year: "numeric"
    });

  const formatDateTime = (value: string) =>
    new Date(value).toLocaleString("en-US", {
      month: "short",
      day: "numeric",
      year: "numeric",
      hour: "numeric",
      minute: "2-digit"
    });

  const mask = (value: string) => "*".repeat(Math.max(value.length, 8));

  const strengthFromPassword = (value: string) => {
    if (!value) return 0;
    const result = zxcvbn(value);
    const buckets = [11, 33, 55, 77, 99];
    return buckets[Math.max(0, Math.min(4, result.score))];
  };

  const statusFromStrength = (strength: number): Status => {
    if (strength >= 77) return "ok";
    if (strength >= 55) return "watch";
    return "alert";
  };

  const strengthLabel = (strength: number) => {
    if (strength >= 99) return "Excellent";
    if (strength >= 77) return "Strong";
    if (strength >= 55) return "Fair";
    if (strength >= 33) return "Weak";
    return "Very weak";
  };

  const randomNumber = (max: number) => {
    const values = new Uint32Array(1);
    crypto.getRandomValues(values);
    return values[0] % max;
  };

  const randomChar = (alphabet: string) => alphabet[randomNumber(alphabet.length)];

  const shuffle = (chars: string[]) => {
    const next = [...chars];

    for (let index = next.length - 1; index > 0; index -= 1) {
      const swapIndex = randomNumber(index + 1);
      const current = next[index];
      next[index] = next[swapIndex];
      next[swapIndex] = current;
    }

    return next;
  };

  const generatePasswordValue = (length: number, includeSpecialCharacters = true) => {
    const safeLength = Math.max(12, Math.min(64, length));
    const lowercase = "abcdefghijkmnopqrstuvwxyz";
    const uppercase = "ABCDEFGHJKLMNPQRSTUVWXYZ";
    const digits = "23456789";
    const all = includeSpecialCharacters ? lowercase + uppercase + digits + symbols : lowercase + uppercase + digits;

    const base = [randomChar(lowercase), randomChar(uppercase), randomChar(digits)];

    if (includeSpecialCharacters) {
      base.push(randomChar(symbols));
    }

    while (base.length < safeLength) {
      base.push(randomChar(all));
    }

    return shuffle(base).join("");
  };

  const isStringWithin = (value: unknown, maxLength: number, allowEmpty = false): value is string =>
    typeof value === "string" && value.length <= maxLength && (allowEmpty || value.trim().length > 0);

  const isSecretWithin = (value: unknown, maxLength: number): value is string =>
    typeof value === "string" && value.length > 0 && value.length <= maxLength;

  const isValidVaultItem = (value: unknown): value is VaultItem => {
    if (!value || typeof value !== "object") return false;
    const item = value as VaultItem;
    return (
      isStringWithin(item.id, 128) &&
      isStringWithin(item.name, 512) &&
      isStringWithin(item.username, 2048) &&
      isSecretWithin(item.password, 16384) &&
      isStringWithin(item.category, 512) &&
      (item.groupId === null || isStringWithin(item.groupId, 128)) &&
      isStringWithin(item.createdAt, 64) &&
      isStringWithin(item.updatedAt, 64) &&
      typeof item.strength === "number" &&
      Number.isInteger(item.strength) &&
      item.strength >= 0 &&
      item.strength <= 100 &&
      (item.status === "ok" || item.status === "watch" || item.status === "alert") &&
      Number.isSafeInteger(item.passwordRevision) &&
      item.passwordRevision >= 0 &&
      item.passwordRevision <= MAX_PASSWORD_REVISION &&
      (item.reviewedPasswordRevision === null ||
        (Number.isSafeInteger(item.reviewedPasswordRevision) &&
          item.reviewedPasswordRevision >= 0 &&
          item.reviewedPasswordRevision <= item.passwordRevision)) &&
      isValidCustomFields(item.customFields)
    );
  };

  const isValidVaultGroup = (value: unknown): value is VaultGroup => {
    if (!value || typeof value !== "object") return false;
    const group = value as VaultGroup;
    return (
      isStringWithin(group.id, 128) &&
      isStringWithin(group.name, 512) &&
      isStringWithin(group.description, 4096, true) &&
      isStringWithin(group.createdAt, 64)
    );
  };

  const isValidVaultSettings = (value: unknown): value is AppSettings => {
    if (!value || typeof value !== "object") return false;
    const candidate = value as AppSettings;
    return (
      Number.isInteger(candidate.defaultGeneratorLength) &&
      candidate.defaultGeneratorLength >= 12 &&
      candidate.defaultGeneratorLength <= 64 &&
      typeof candidate.autoCopyGeneratedPasswords === "boolean" &&
      typeof candidate.confirmBeforeDelete === "boolean" &&
      typeof candidate.revealSelectedPasswordsByDefault === "boolean" &&
      typeof candidate.showStrengthFeedback === "boolean" &&
      isStringWithin(candidate.backupFilePrefix, 128) &&
      Number.isInteger(candidate.autoLockMinutes) &&
      candidate.autoLockMinutes >= 0 &&
      candidate.autoLockMinutes <= 120
    );
  };

  const mergeSettings = (value: unknown): AppSettings => {
    if (!value || typeof value !== "object") return cloneSettings();
    const candidate = value as Partial<AppSettings>;

    return {
      defaultGeneratorLength:
        typeof candidate.defaultGeneratorLength === "number"
          ? Math.max(12, Math.min(64, candidate.defaultGeneratorLength))
          : initialSettings.defaultGeneratorLength,
      autoCopyGeneratedPasswords: Boolean(candidate.autoCopyGeneratedPasswords),
      confirmBeforeDelete:
        candidate.confirmBeforeDelete === undefined ? initialSettings.confirmBeforeDelete : Boolean(candidate.confirmBeforeDelete),
      revealSelectedPasswordsByDefault: Boolean(candidate.revealSelectedPasswordsByDefault),
      showStrengthFeedback:
        candidate.showStrengthFeedback === undefined ? initialSettings.showStrengthFeedback : Boolean(candidate.showStrengthFeedback),
      backupFilePrefix:
        typeof candidate.backupFilePrefix === "string" &&
        candidate.backupFilePrefix.trim() &&
        candidate.backupFilePrefix.trim() !== LEGACY_BACKUP_FILE_PREFIX
          ? candidate.backupFilePrefix.trim()
          : initialSettings.backupFilePrefix,
      autoLockMinutes:
        typeof candidate.autoLockMinutes === "number" && candidate.autoLockMinutes >= 0
          ? Math.min(120, Math.floor(candidate.autoLockMinutes))
          : initialSettings.autoLockMinutes
    };
  };

  let section: Section = "passwords";
  let items = cloneItems();
  let groups = cloneGroups();
  let settings = cloneSettings();
  let hasHydrated = false;
  let sidebarCollapsed = false;
  let workspaceElement: HTMLElement | null = null;
  let passwordTableWrap: HTMLDivElement | null = null;
  let showPasswordTableOverflowHint = false;

  let activeItemId = "";
  let revealPassword = false;
  let managementSearch = "";
  let reviewSearch = "";
  let reviewFilter: ReviewFilter = "all";
  let reviewItemId = "";
  let reviewRevealPassword = false;
  let reviewFeedback = "";
  let pendingReviewAcceptanceId: string | null = null;
  let reviewItemHeading: HTMLElement | null = null;
  let acceptRiskButton: HTMLButtonElement | null = null;
  let reviewDialogCancelButton: HTMLButtonElement | null = null;
  let reviewItems: VaultItem[] = [];
  let reviewVisibleItems: VaultItem[] = [];
  let currentReviewItem: VaultItem | null = null;
  let sortKey: SortKey = "created-desc";
  let groupMode: GroupMode = "flat";

  let editorItemId: string | null = null;
  let entryName = "";
  let entryUsername = "";
  let entryCategory = "";
  let entryPassword = "";
  let entryGroupId = "";
  let entryCustomFields: CustomField[] = [];
  let expandedItemId = "";

  let generatorLength = initialSettings.defaultGeneratorLength;
  let generatorMode: GeneratorMode = "with-symbols";
  let generatedPassword = generatePasswordValue(generatorLength, true);
  let generatorFeedback = "";
  let copyFeedback = "";
  let backupFeedback = "";

  let newGroupName = "";
  let newGroupDescription = "";
  let editingGroupId: string | null = null;
  let editingGroupName = "";
  let editingGroupDescription = "";
  let pendingPasswordDeleteId: string | null = null;
  let pendingGroupDeleteId: string | null = null;

  let vaultStatus: VaultStatus = "loading";
  let lockPassword = "";
  let lockConfirmPassword = "";
  let lockError = "";
  let lockBusy = false;
  let currentMasterPassword = "";
  let newMasterPassword = "";
  let confirmNewMasterPassword = "";
  let changePasswordError = "";
  let changePasswordSuccess = "";
  let changePasswordBusy = false;
  let createMode = false;
  let restoreFileName = "";
  let restoreFileContent = "";
  let restoreKind: BackupKind = "encrypted";
  let restorePassword = "";
  let restoreConfirmPassword = "";
  let restoreError = "";
  let restoreBusy = false;
  let restorePreview: BackupPreview | null = null;
  let saveQueue: VaultSaveQueue | null = null;
  let savePhase: SavePhase = "saved";
  let saveError = "";
  let lockBlockedMessage = "";
  let lockRecoveryBusy = false;
  let clipboardClearTimer: ReturnType<typeof setTimeout> | null = null;
  let externalLinkError = "";
  let ownedClipboardValue = "";
  let idleTimer: ReturnType<typeof setTimeout> | null = null;
  let activityHandler: ((event: Event) => void) | null = null;
  let lastActivityAt = 0;
  let closeUnlisten: (() => void) | null = null;
  let lifecycleUnlisten: (() => void) | null = null;
  let allowWindowClose = false;
  let closeAfterRecovery = false;
  let lifecycleShielded = false;

  const ACTIVITY_THROTTLE_MS = 1000;
  const SAVE_DEBOUNCE_MS = 250;
  const CLIPBOARD_CLEAR_MS = 30_000;

  const getGroup = (groupId: string | null) => groups.find((group) => group.id === groupId) ?? null;

  const resetEditor = () => {
    editorItemId = null;
    entryName = "";
    entryUsername = "";
    entryCategory = "";
    entryPassword = "";
    entryGroupId = "";
    entryCustomFields = [];
  };

  const beginCreatePassword = () => {
    resetEditor();
    section = "main";
  };

  const loadEditorFromItem = (item: VaultItem) => {
    editorItemId = item.id;
    entryName = item.name;
    entryUsername = item.username;
    entryCategory = item.category;
    entryPassword = item.password;
    entryGroupId = item.groupId ?? "";
    entryCustomFields = cloneCustomFields(item.customFields);
  };

  const beginEditPassword = (item: VaultItem) => {
    loadEditorFromItem(item);
    section = "main";
  };

  const beginInlineEditPassword = (item: VaultItem) => {
    loadEditorFromItem(item);
  };

  const beginReviewEdit = (item: VaultItem) => {
    loadEditorFromItem(item);
    reviewRevealPassword = false;
    reviewFeedback = "";
  };

  const closeReviewEditor = () => {
    resetEditor();
    reviewRevealPassword = false;
  };

  const focusCurrentReviewItem = async () => {
    await tick();
    reviewItemHeading?.focus();
  };

  const setSection = (next: Section) => {
    section = next;
    expandedItemId = "";
    revealPassword = settings.revealSelectedPasswordsByDefault;
    reviewRevealPassword = false;
    reviewFeedback = "";
    if (next !== "review" && editorItemId) resetEditor();
    tick().then(() => {
      if (workspaceElement) workspaceElement.scrollTop = 0;
    });
  };

  const openReview = () => {
    setSection("review");
    if (!reviewItems.some((item) => item.id === reviewItemId)) {
      reviewItemId = reviewItems[0]?.id ?? "";
    }
  };

  const selectReviewItem = (itemId: string) => {
    reviewItemId = itemId;
    reviewRevealPassword = false;
    reviewFeedback = "";
    resetEditor();
    void focusCurrentReviewItem();
  };

  const setReviewFilter = (filter: ReviewFilter) => {
    reviewFilter = filter;
    reviewItemId = "";
    reviewRevealPassword = false;
    reviewFeedback = "";
    resetEditor();
  };

  const skipReviewItem = () => {
    if (!currentReviewItem || reviewVisibleItems.length < 2) return;
    const currentIndex = reviewVisibleItems.findIndex((item) => item.id === currentReviewItem?.id);
    const next = reviewVisibleItems[(currentIndex + 1) % reviewVisibleItems.length];
    selectReviewItem(next.id);
  };

  const requestAcceptReviewRisk = (itemId: string) => {
    pendingReviewAcceptanceId = itemId;
    tick().then(() => reviewDialogCancelButton?.focus());
  };

  const closeAcceptReviewDialog = async () => {
    pendingReviewAcceptanceId = null;
    await tick();
    acceptRiskButton?.focus();
  };

  const confirmAcceptReviewRisk = () => {
    if (!pendingReviewAcceptanceId) return;
    const targetId = pendingReviewAcceptanceId;
    const nextId = reviewItems.find((item) => item.id !== targetId)?.id ?? "";
    items = items.map((item) =>
      item.id === targetId
        ? { ...item, reviewedPasswordRevision: item.passwordRevision }
        : item
    );
    pendingReviewAcceptanceId = null;
    reviewItemId = nextId;
    reviewRevealPassword = false;
    resetEditor();
    void focusCurrentReviewItem();
  };

  const handleReviewDialogKeydown = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || !pendingReviewAcceptanceId) return;
    event.preventDefault();
    void closeAcceptReviewDialog();
  };

  const toggleItemDetails = (itemId: string) => {
    expandedItemId = expandedItemId === itemId ? "" : itemId;
  };

  const toggleSidebar = () => {
    sidebarCollapsed = !sidebarCollapsed;
  };

  const updateItemGroup = (itemId: string, groupId: string) => {
    items = items.map((item) =>
      item.id === itemId
        ? {
            ...item,
            groupId: groupId || null,
            updatedAt: new Date().toISOString()
          }
        : item
    );
  };

  const updateItemGroupFromEvent = (itemId: string, event: Event) => {
    const select = event.currentTarget as HTMLSelectElement;
    updateItemGroup(itemId, select.value);
  };

  const updatePasswordTableOverflowHint = () => {
    if (!passwordTableWrap || section !== "passwords" || groupMode !== "flat") {
      showPasswordTableOverflowHint = false;
      return;
    }

    const { scrollWidth, clientWidth, scrollLeft } = passwordTableWrap;
    showPasswordTableOverflowHint = scrollWidth - clientWidth - scrollLeft > 6;
  };

  const savePassword = () => {
    const name = entryName.trim();
    const username = entryUsername.trim();
    const password = entryPassword;

    if (!name || !username || !password) return;

    const customFields = normalizeCustomFields(entryCustomFields);

    const now = new Date().toISOString();
    const strength = strengthFromPassword(password);
    const status = statusFromStrength(strength);
    const wasReviewEdit = section === "review" && Boolean(editorItemId);
    let savedItem: VaultItem | null = null;

    if (editorItemId) {
      items = items.map((item) => {
        if (item.id !== editorItemId) return item;
        const passwordChanged = item.password !== password;
        const wrappedRevision = passwordChanged && item.passwordRevision >= MAX_PASSWORD_REVISION;
        savedItem = {
          ...item,
          name,
          username,
          password,
          category: entryCategory.trim() || "General",
          groupId: entryGroupId || null,
          updatedAt: now,
          strength,
          status,
          passwordRevision: passwordChanged ? (wrappedRevision ? 1 : item.passwordRevision + 1) : item.passwordRevision,
          reviewedPasswordRevision: wrappedRevision ? null : item.reviewedPasswordRevision,
          customFields
        };
        return savedItem;
      });
      activeItemId = editorItemId;
    } else {
      const nextItem: VaultItem = {
        id: createId("item"),
        name,
        username,
        password,
        category: entryCategory.trim() || "General",
        groupId: entryGroupId || null,
        createdAt: now,
        updatedAt: now,
        strength,
        status,
        passwordRevision: 1,
        reviewedPasswordRevision: null,
        customFields
      };

      items = [nextItem, ...items];
      activeItemId = nextItem.id;
      savedItem = nextItem;
    }

    revealPassword = settings.revealSelectedPasswordsByDefault;
    reviewRevealPassword = false;
    resetEditor();

    if (wasReviewEdit && savedItem) {
      if (!needsReview(savedItem)) {
        reviewFeedback = "Password improved. This item no longer needs review.";
        reviewItemId = reviewItems.find((item) => item.id !== savedItem?.id)?.id ?? "";
      } else {
        reviewFeedback = "Saved. This password still needs more improvement to reach Strong.";
        reviewItemId = savedItem.id;
      }
      void focusCurrentReviewItem();
    }
  };

  const deletePassword = (itemId: string) => {
    const target = items.find((item) => item.id === itemId);
    if (!target) return;

    items = items.filter((item) => item.id !== itemId);

    if (editorItemId === itemId) {
      resetEditor();
    }

    if (activeItemId === itemId) {
      activeItemId = "";
      revealPassword = settings.revealSelectedPasswordsByDefault;
    }
    if (reviewItemId === itemId) {
      reviewItemId = "";
      reviewRevealPassword = false;
    }
  };

  const requestDeletePassword = (itemId: string) => {
    const item = items.find((entry) => entry.id === itemId);
    if (!item) return;

    if (!settings.confirmBeforeDelete) {
      deletePassword(itemId);
      return;
    }

    pendingPasswordDeleteId = itemId;
  };

  const closeDeletePasswordDialog = () => {
    pendingPasswordDeleteId = null;
  };

  const confirmDeletePassword = () => {
    if (!pendingPasswordDeleteId) return;
    const target = pendingPasswordDeleteId;
    pendingPasswordDeleteId = null;
    deletePassword(target);
  };

  const createGroup = () => {
    const name = newGroupName.trim();
    if (!name) return;

    groups = [
      ...groups,
      {
        id: createId("group"),
        name,
        description: newGroupDescription.trim(),
        createdAt: new Date().toISOString()
      }
    ];

    newGroupName = "";
    newGroupDescription = "";
  };

  const startRenameGroup = (group: VaultGroup) => {
    editingGroupId = group.id;
    editingGroupName = group.name;
    editingGroupDescription = group.description;
  };

  const cancelGroupRename = () => {
    editingGroupId = null;
    editingGroupName = "";
    editingGroupDescription = "";
  };

  const saveGroupRename = () => {
    if (!editingGroupId) return;

    const name = editingGroupName.trim();
    if (!name) return;

    groups = groups.map((group) =>
      group.id === editingGroupId
        ? {
            ...group,
            name,
            description: editingGroupDescription.trim()
          }
        : group
    );

    cancelGroupRename();
  };

  const deleteGroup = (groupId: string) => {
    const group = groups.find((entry) => entry.id === groupId);
    if (!group) return;

    groups = groups.filter((entry) => entry.id !== groupId);
    items = items.map((item) =>
      item.groupId === groupId
        ? {
            ...item,
            groupId: null,
            updatedAt: new Date().toISOString()
          }
        : item
    );

    if (entryGroupId === groupId) {
      entryGroupId = "";
    }

    if (editingGroupId === groupId) {
      cancelGroupRename();
    }
  };

  const requestDeleteGroup = (groupId: string) => {
    const group = groups.find((entry) => entry.id === groupId);
    if (!group) return;
    pendingGroupDeleteId = groupId;
  };

  const closeDeleteGroupDialog = () => {
    pendingGroupDeleteId = null;
  };

  const confirmDeleteGroup = () => {
    if (!pendingGroupDeleteId) return;
    const target = pendingGroupDeleteId;
    pendingGroupDeleteId = null;
    deleteGroup(target);
  };

  const syncGeneratorLength = () => {
    generatorLength = Math.max(12, Math.min(64, Number(generatorLength) || settings.defaultGeneratorLength));
  };

  const refreshGeneratedPassword = () => {
    syncGeneratorLength();
    generatedPassword = generatePasswordValue(generatorLength, generatorMode === "with-symbols");
  };

  const setFeedback = (kind: "generator" | "copy" | "backup", message: string) => {
    if (kind === "generator") {
      generatorFeedback = message;
    } else if (kind === "copy") {
      copyFeedback = message;
    } else {
      backupFeedback = message;
    }

    window.setTimeout(() => {
      if (kind === "generator") {
        generatorFeedback = "";
      } else if (kind === "copy") {
        copyFeedback = "";
      } else {
        backupFeedback = "";
      }
    }, 2200);
  };

  const serializeVaultPayload = (exportedAt?: string) =>
    JSON.stringify({
      version: VAULT_PAYLOAD_VERSION,
      ...(exportedAt ? { exportedAt } : {}),
      groups,
      items,
      settings
    });

  const applyVaultPayload = (json: string) => {
    const parsed = JSON.parse(json) as {
      version?: unknown;
      groups?: unknown;
      items?: unknown;
      settings?: unknown;
    };
    if (parsed.version !== VAULT_PAYLOAD_VERSION) {
      throw new Error("This vault uses an unsupported payload version.");
    }
    if (!Array.isArray(parsed.groups) || !parsed.groups.every(isValidVaultGroup)) {
      throw new Error("This vault contains invalid group data.");
    }
    if (!Array.isArray(parsed.items) || !parsed.items.every(isValidVaultItem)) {
      throw new Error("This vault contains invalid password data.");
    }
    if (
      !isValidVaultSettings(parsed.settings)
    ) {
      throw new Error("This vault contains invalid settings.");
    }

    const groupIds = new Set(parsed.groups.map((group) => group.id));
    const itemIds = new Set(parsed.items.map((item) => item.id));
    if (
      groupIds.size !== parsed.groups.length ||
      itemIds.size !== parsed.items.length ||
      parsed.items.some((item) => item.groupId !== null && !groupIds.has(item.groupId))
    ) {
      throw new Error("This vault contains invalid or duplicate record references.");
    }

    groups = parsed.groups.map((group) => ({ ...group }));
    items = parsed.items.map((item) => ({ ...item }));
    settings = mergeSettings(parsed.settings);
  };

  const updateSaveState = (state: SaveState) => {
    savePhase = state.phase;
    saveError = state.error;
  };

  const initializeSaveQueue = (savedPayload: string) => {
    saveQueue?.dispose();
    saveQueue = new VaultSaveQueue({
      getPayload: serializeVaultPayload,
      save: async (payload) => {
        await invoke("save_vault", { payload });
      },
      onState: updateSaveState,
      delayMs: SAVE_DEBOUNCE_MS
    });
    saveQueue.markSaved(savedPayload);
  };

  const resetEphemeralVaultUiState = () => {
    activeItemId = "";
    revealPassword = false;
    managementSearch = "";
    reviewSearch = "";
    reviewFilter = "all";
    reviewItemId = "";
    reviewRevealPassword = false;
    reviewFeedback = "";
    pendingReviewAcceptanceId = null;
    resetEditor();
    cancelGroupRename();
    pendingPasswordDeleteId = null;
    pendingGroupDeleteId = null;
    copyFeedback = "";
    backupFeedback = "";
    generatedPassword = "";
    restoreFileName = "";
    restoreFileContent = "";
    restoreKind = "encrypted";
    restorePassword = "";
    restoreConfirmPassword = "";
    restoreError = "";
    restorePreview = null;
    currentMasterPassword = "";
    newMasterPassword = "";
    confirmNewMasterPassword = "";
    changePasswordError = "";
    changePasswordSuccess = "";
    changePasswordBusy = false;
  };

  const handleChangePasswordSubmit = async () => {
    if (changePasswordBusy) return;
    if (!currentMasterPassword || !newMasterPassword || !confirmNewMasterPassword) {
      changePasswordError = "All fields are required.";
      changePasswordSuccess = "";
      return;
    }
    if (newMasterPassword.length < 8) {
      changePasswordError = "New master password must be at least 8 characters.";
      changePasswordSuccess = "";
      return;
    }
    if (newMasterPassword !== confirmNewMasterPassword) {
      changePasswordError = "New passwords do not match.";
      changePasswordSuccess = "";
      return;
    }
    changePasswordBusy = true;
    changePasswordError = "";
    changePasswordSuccess = "";
    try {
      await flushPendingSave();
      const payload = serializeVaultPayload();
      await invoke("change_master_password", {
        currentPassword: currentMasterPassword,
        newPassword: newMasterPassword,
        payload
      });
      saveQueue?.markSaved(payload);
      changePasswordSuccess = "Master password updated successfully.";
      currentMasterPassword = "";
      newMasterPassword = "";
      confirmNewMasterPassword = "";
      noteActivity();
    } catch (error) {
      changePasswordError = typeof error === "string" ? error : "Failed to change master password.";
    } finally {
      changePasswordBusy = false;
    }
  };

  const cancelSecurityOperation = async () => {
    try {
      await invoke("cancel_vault_operation");
      if (lockBusy) lockError = "Cancelling security operation…";
      if (restoreBusy) restoreError = "Cancelling security operation…";
      if (changePasswordBusy) changePasswordError = "Cancelling security operation…";
    } catch (error) {
      const message = typeof error === "string" ? error : "InvisPod could not cancel the operation.";
      if (lockBusy) lockError = message;
      if (restoreBusy) restoreError = message;
      if (changePasswordBusy) changePasswordError = message;
    }
  };

  const stopIdleTimer = () => {
    if (idleTimer !== null) {
      clearTimeout(idleTimer);
      idleTimer = null;
    }
  };

  const scheduleIdleTimer = () => {
    stopIdleTimer();
    const minutes = Math.max(0, Math.floor(settings.autoLockMinutes ?? 0));
    if (minutes <= 0 || vaultStatus !== "unlocked") return;
    idleTimer = setTimeout(() => {
      void lockNow("Vault locked after inactivity.");
    }, minutes * 60_000);
  };

  const noteActivity = () => {
    if (vaultStatus !== "unlocked") return;
    const now = Date.now();
    if (now - lastActivityAt < ACTIVITY_THROTTLE_MS) return;
    lastActivityAt = now;
    scheduleIdleTimer();
  };

  const startIdleTimer = () => {
    if (activityHandler) return;
    activityHandler = () => noteActivity();
    window.addEventListener("mousemove", activityHandler, { passive: true });
    window.addEventListener("mousedown", activityHandler, { passive: true });
    window.addEventListener("keydown", activityHandler, { passive: true });
    window.addEventListener("touchstart", activityHandler, { passive: true });
    scheduleIdleTimer();
  };

  const detachIdleTimer = () => {
    stopIdleTimer();
    if (activityHandler) {
      window.removeEventListener("mousemove", activityHandler);
      window.removeEventListener("mousedown", activityHandler);
      window.removeEventListener("keydown", activityHandler);
      window.removeEventListener("touchstart", activityHandler);
      activityHandler = null;
    }
  };

  const flushPendingSave = async () => {
    await saveQueue?.flush();
  };

  const scheduleVaultSave = () => {
    if (vaultStatus === "unlocked") saveQueue?.schedule();
  };

  const retrySave = async () => {
    try {
      await flushPendingSave();
    } catch {
      // The queue retains the latest revision and publishes the failure details.
    }
  };

  const clearOwnedClipboard = async () => {
    if (clipboardClearTimer !== null) {
      clearTimeout(clipboardClearTimer);
      clipboardClearTimer = null;
    }
    const value = ownedClipboardValue;
    ownedClipboardValue = "";
    if (!value) return;
    try {
      if ((await readText()) === value) {
        await clearClipboard();
      }
    } catch {
      // Clipboard permissions may no longer be available while the app is locking.
    }
  };

  const completeLock = (message: string) => {
    detachIdleTimer();
    saveQueue?.dispose();
    saveQueue = null;
    resetEphemeralVaultUiState();
    groups = [];
    items = [];
    expandedItemId = "";
    savePhase = "saved";
    saveError = "";
    lockBlockedMessage = "";
    hasHydrated = false;
    lockPassword = "";
    lockConfirmPassword = "";
    lockError = message;
    createMode = false;
    vaultStatus = "locked";
    lifecycleShielded = false;
  };

  const lockNow = async (message = "") => {
    stopIdleTimer();
    try {
      await flushPendingSave();
      await clearOwnedClipboard();
      await invoke("lock_vault");
      completeLock(message);
      return true;
    } catch (error) {
      const detail = typeof error === "string" ? error : "InvisPod could not save and lock the vault.";
      savePhase = "failed";
      saveError = detail;
      lockBlockedMessage = message || "Lock requested.";
      return false;
    }
  };

  const retrySaveAndLock = async () => {
    if (lockRecoveryBusy) return;
    lockRecoveryBusy = true;
    try {
      const shouldClose = closeAfterRecovery;
      const locked = await lockNow(lockBlockedMessage);
      if (locked && shouldClose) {
        allowWindowClose = true;
        await getCurrentWindow().destroy();
      }
    } finally {
      lockRecoveryBusy = false;
    }
  };

  const lockAndDiscardUnsaved = async () => {
    if (lockRecoveryBusy) return;
    lockRecoveryBusy = true;
    try {
      await clearOwnedClipboard();
      await invoke("lock_vault");
      completeLock("Vault locked. Unsaved changes were discarded at your request.");
      if (closeAfterRecovery) {
        allowWindowClose = true;
        await getCurrentWindow().destroy();
      }
    } catch (error) {
      saveError = typeof error === "string" ? error : "InvisPod could not lock the vault.";
    } finally {
      lockRecoveryBusy = false;
    }
  };

  const handleUnlockSubmit = async () => {
    if (lockBusy) return;
    if (createMode) {
      if (lockPassword.length < 8) {
        lockError = "Master password must be at least 8 characters.";
        return;
      }
      if (lockPassword !== lockConfirmPassword) {
        lockError = "Passwords do not match.";
        return;
      }
      lockBusy = true;
      lockError = "";
      try {
        const initialPayload = JSON.stringify({
          version: VAULT_PAYLOAD_VERSION,
          groups: cloneGroups(),
          items: cloneItems(),
          settings
        });
        await invoke("create_vault", {
          masterPassword: lockPassword,
          initialPayload
        });
        const json = await invoke<string>("unlock_vault", { masterPassword: lockPassword });
        applyVaultPayload(json);
        finishUnlock(json);
      } catch (error) {
        await invoke("lock_vault").catch(() => undefined);
        lockError =
          typeof error === "string"
            ? error
            : error instanceof Error
              ? error.message
              : "Could not create vault.";
      } finally {
        lockBusy = false;
      }
    } else {
      if (!lockPassword) {
        lockError = "Enter your master password.";
        return;
      }
      lockBusy = true;
      lockError = "";
      try {
        const json = await invoke<string>("unlock_vault", { masterPassword: lockPassword });
        applyVaultPayload(json);
        finishUnlock(json);
      } catch (error) {
        await invoke("lock_vault").catch(() => undefined);
        lockError =
          typeof error === "string"
            ? error
            : error instanceof Error
              ? error.message
              : "Could not unlock vault.";
      } finally {
        lockBusy = false;
      }
    }
  };

  const finishUnlock = (savedPayload: string) => {
    lockPassword = "";
    lockConfirmPassword = "";
    lockError = "";
    vaultStatus = "unlocked";
    activeItemId = "";
    revealPassword = settings.revealSelectedPasswordsByDefault;
    generatorLength = settings.defaultGeneratorLength;
    generatedPassword = generatePasswordValue(generatorLength, generatorMode === "with-symbols");
    initializeSaveQueue(savedPayload);
    hasHydrated = true;
    lastActivityAt = Date.now();
    startIdleTimer();
  };

  const handleManualLock = () => {
    closeAfterRecovery = false;
    void lockNow("");
  };

  const beginRestore = async (event: Event) => {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    if (file.size > MAX_BACKUP_FILE_BYTES) {
      cancelRestore();
      restoreError = "Backup file is too large.";
      return;
    }
    try {
      restoreFileContent = await file.text();
      restoreFileName = file.name;
      restoreKind = detectBackupKind(restoreFileContent);
      restorePassword = "";
      restoreConfirmPassword = "";
      restoreError = "";
      restorePreview = null;
    } catch {
      restoreFileContent = "";
      restoreFileName = "";
      restoreKind = "encrypted";
      restorePassword = "";
      restoreConfirmPassword = "";
      restoreError = "Could not read the selected file.";
    }
  };

  const cancelRestore = () => {
    restoreFileContent = "";
    restoreFileName = "";
    restoreKind = "encrypted";
    restorePassword = "";
    restoreConfirmPassword = "";
    restoreError = "";
    restorePreview = null;
  };

  const handleRestoreSubmit = async () => {
    if (!restoreFileContent || restoreBusy || (restoreKind === "encrypted" && !restorePassword)) return;
    restoreBusy = true;
    restoreError = "";
    try {
      restorePreview =
        restoreKind === "legacy-plaintext"
          ? await invoke<BackupPreview>("inspect_legacy_backup", {
              backupJson: restoreFileContent
            })
          : await invoke<BackupPreview>("inspect_backup", {
              masterPassword: restorePassword,
              backupJson: restoreFileContent
            });
    } catch (error) {
      restorePreview = null;
      restoreError = typeof error === "string" ? error : "InvisPod could not validate this backup.";
    } finally {
      restoreBusy = false;
    }
  };

  const confirmRestore = async () => {
    if (!restorePreview || !restoreFileContent || !restorePassword || restoreBusy) return;
    if (restoreKind === "legacy-plaintext") {
      if (restorePassword.length < 8) {
        restoreError = "New master password must be at least 8 characters.";
        return;
      }
      if (restorePassword !== restoreConfirmPassword) {
        restoreError = "New master passwords do not match.";
        return;
      }
    }
    restoreBusy = true;
    restoreError = "";
    try {
      const json =
        restoreKind === "legacy-plaintext"
          ? await invoke<string>("restore_legacy_backup", {
              newMasterPassword: restorePassword,
              backupJson: restoreFileContent
            })
          : await invoke<string>("restore_backup", {
              masterPassword: restorePassword,
              backupJson: restoreFileContent
            });
      applyVaultPayload(json);
      restoreFileContent = "";
      restoreFileName = "";
      restoreKind = "encrypted";
      restorePassword = "";
      restoreConfirmPassword = "";
      restorePreview = null;
      finishUnlock(json);
    } catch (error) {
      restoreError = typeof error === "string" ? error : "Restore failed.";
    } finally {
      restoreBusy = false;
    }
  };

  const copyText = async (value: string, kind: "generator" | "copy") => {
    try {
      await writeText(value, { label: "InvisPod password" });
      if (clipboardClearTimer !== null) clearTimeout(clipboardClearTimer);
      ownedClipboardValue = value;
      clipboardClearTimer = setTimeout(() => {
        void clearOwnedClipboard();
      }, CLIPBOARD_CLEAR_MS);
      setFeedback(kind, "Copied to clipboard.");
      noteActivity();
    } catch {
      setFeedback(kind, "Clipboard access was blocked.");
    }
  };

  const openTrustedUrl = async (url: string) => {
    externalLinkError = "";
    try {
      await openUrl(url);
    } catch {
      externalLinkError = "InvisPod could not open this link. Visit the Privacy or Support page from the project website.";
    }
  };

  const generatePassword = async () => {
    refreshGeneratedPassword();

    if (settings.autoCopyGeneratedPasswords) {
      await copyText(generatedPassword, "generator");
    } else {
      setFeedback("generator", "Generated a fresh password.");
    }
  };

  const useGeneratedPassword = () => {
    entryPassword = generatedPassword;
    setFeedback("generator", "Moved generated password into the editor.");
  };

  const exportBackup = async () => {
    if (vaultStatus !== "unlocked") return;
    try {
      await flushPendingSave();
      const payload = serializeVaultPayload(new Date().toISOString());
      const encrypted = await invoke<string>("export_backup", { payload });
      const blob = new Blob([encrypted], { type: "application/octet-stream" });
      const link = document.createElement("a");
      const stamp = new Date().toISOString().slice(0, 10);
      const safePrefix = settings.backupFilePrefix.trim() || "invispod-backup";
      const objectUrl = URL.createObjectURL(blob);

      link.href = objectUrl;
      link.download = `${safePrefix}-${stamp}.kpbak`;
      link.click();
      URL.revokeObjectURL(objectUrl);

      setFeedback("backup", "Encrypted backup exported (.kpbak).");
    } catch (error) {
      setFeedback("backup", typeof error === "string" ? error : "Backup export failed.");
    }
  };

  let resizeHandler: (() => void) | null = null;

  const handleLifecycleLockRequest = async (reason: string) => {
    closeAfterRecovery = false;
    lifecycleShielded = true;
    await tick();
    const message = `Vault locked for system security. ${reason}`;
    const savedAndLocked = await lockNow(message);
    if (savedAndLocked) return;

    try {
      await clearOwnedClipboard();
      await invoke("lock_vault");
      completeLock(
        `${message} InvisPod could not save the newest revision, so it was discarded before the vault was locked.`
      );
    } catch (error) {
      savePhase = "failed";
      saveError = typeof error === "string" ? error : "InvisPod could not complete the security lock.";
      lifecycleShielded = true;
    }
  };

  onMount(async () => {
    resizeHandler = () => updatePasswordTableOverflowHint();
    window.addEventListener("resize", resizeHandler);

    try {
      const appWindow = getCurrentWindow();
      lifecycleUnlisten = await listen<LifecycleLockEvent>(
        "invispod://lifecycle-lock-requested",
        (event) => {
          void handleLifecycleLockRequest(event.payload.reason);
        }
      );
      closeUnlisten = await appWindow.onCloseRequested(async (event) => {
        if (allowWindowClose || vaultStatus !== "unlocked") return;
        event.preventDefault();
        stopIdleTimer();
        try {
          await flushPendingSave();
          await clearOwnedClipboard();
          await invoke("lock_vault");
          allowWindowClose = true;
          await appWindow.destroy();
        } catch (error) {
          savePhase = "failed";
          saveError = typeof error === "string" ? error : "InvisPod could not save before closing.";
          lockBlockedMessage = "Close requested.";
          closeAfterRecovery = true;
        }
      });
    } catch {
      // Browser-only previews do not expose a native Tauri window.
    }

    try {
      const settingsRaw = localStorage.getItem(STORAGE_KEY_SETTINGS);
      if (settingsRaw) {
        settings = mergeSettings(JSON.parse(settingsRaw));
      }
      const sidebarRaw = localStorage.getItem(STORAGE_KEY_SIDEBAR);
      if (sidebarRaw !== null) {
        sidebarCollapsed = sidebarRaw === "true";
      }
    } catch {
      settings = cloneSettings();
      sidebarCollapsed = false;
    }

    generatorLength = settings.defaultGeneratorLength;
    generatedPassword = generatePasswordValue(generatorLength, generatorMode === "with-symbols");

    try {
      const exists = await invoke<boolean>("vault_exists");
      if (exists) {
        createMode = false;
        vaultStatus = "locked";
      } else {
        createMode = true;
        vaultStatus = "needs-create";
      }
    } catch (error) {
      console.error("vault_exists failed", error);
      createMode = false;
      vaultStatus = "locked";
      lockError = "Could not contact the secure vault. Restart InvisPod.";
    }
  });

  onDestroy(() => {
    if (resizeHandler) {
      window.removeEventListener("resize", resizeHandler);
      resizeHandler = null;
    }
    closeUnlisten?.();
    closeUnlisten = null;
    lifecycleUnlisten?.();
    lifecycleUnlisten = null;
    detachIdleTimer();
    saveQueue?.dispose();
    saveQueue = null;
    if (clipboardClearTimer !== null) clearTimeout(clipboardClearTimer);
    clipboardClearTimer = null;
    ownedClipboardValue = "";
  });

  $: if (hasHydrated && vaultStatus === "unlocked") {
    void (groups, items, settings);
    scheduleVaultSave();
  }

  $: {
    try {
      localStorage.setItem(STORAGE_KEY_SETTINGS, JSON.stringify(settings));
      localStorage.setItem(STORAGE_KEY_SIDEBAR, String(sidebarCollapsed));
    } catch {
      /* localStorage unavailable */
    }
  }

  $: if (vaultStatus === "unlocked") {
    scheduleIdleTimer();
  }

  $: if (hasHydrated && section === "settings" && generatorLength !== settings.defaultGeneratorLength) {
    generatorLength = settings.defaultGeneratorLength;
  }

  $: searchableItems = items.filter((item) => {
    const term = managementSearch.trim().toLowerCase();
    if (!term) return true;

    const groupName = getGroup(item.groupId)?.name.toLowerCase() ?? "";

    return (
      item.name.toLowerCase().includes(term) ||
      item.username.toLowerCase().includes(term) ||
      item.category.toLowerCase().includes(term) ||
      groupName.includes(term) ||
      customFieldsMatch(item.customFields, term)
    );
  });

  $: sortedItems = [...searchableItems].sort((left, right) => {
    if (sortKey === "created-asc") {
      return new Date(left.createdAt).getTime() - new Date(right.createdAt).getTime();
    }

    if (sortKey === "updated-desc") {
      return new Date(right.updatedAt).getTime() - new Date(left.updatedAt).getTime();
    }

    if (sortKey === "name-asc") {
      return left.name.localeCompare(right.name);
    }

    if (sortKey === "strength-desc") {
      return right.strength - left.strength;
    }

    if (sortKey === "category-asc") {
      return left.category.localeCompare(right.category) || left.name.localeCompare(right.name);
    }

    return new Date(right.createdAt).getTime() - new Date(left.createdAt).getTime();
  });

  $: if (section === "passwords" && sortedItems.length && !sortedItems.some((item) => item.id === activeItemId)) {
    activeItemId = sortedItems[0].id;
  }
  $: reviewItems = sortReviewItems(items.filter(needsReview));
  $: reviewVisibleItems = reviewItems.filter((item) => {
    if (!matchesReviewFilter(item, reviewFilter)) return false;
    const term = reviewSearch.trim().toLowerCase();
    if (!term) return true;
    const groupName = getGroup(item.groupId)?.name.toLowerCase() ?? "";
    return (
      item.name.toLowerCase().includes(term) ||
      item.username.toLowerCase().includes(term) ||
      item.category.toLowerCase().includes(term) ||
      groupName.includes(term) ||
      customFieldsMatch(item.customFields, term)
    );
  });
  $: if (section === "review" && reviewVisibleItems.length && !reviewVisibleItems.some((item) => item.id === reviewItemId)) {
    reviewItemId = reviewVisibleItems[0].id;
  }
  $: currentReviewItem = reviewVisibleItems.find((item) => item.id === reviewItemId) ?? null;
  $: flaggedCount = reviewItems.length;
  $: reviewedWeakCount = items.filter((item) => item.status !== "ok" && !needsReview(item)).length;
  $: reviewProgress = flaggedCount === 0
    ? 100
    : Math.round((reviewedWeakCount / Math.max(1, reviewedWeakCount + flaggedCount)) * 100);
  $: totalGroups = groups.length;
  $: activeGroupCount = groups.filter((group) => items.some((item) => item.groupId === group.id)).length;
  $: groupedItems = groups.map((group) => ({
    group,
    items: sortedItems.filter((item) => item.groupId === group.id)
  }));
  $: ungroupedItems = sortedItems.filter((item) => !item.groupId);
  $: generatedStrength = strengthFromPassword(generatedPassword);
  $: editorStrength = entryPassword ? strengthFromPassword(entryPassword) : 0;
  $: pendingDeletePassword = pendingPasswordDeleteId ? items.find((item) => item.id === pendingPasswordDeleteId) ?? null : null;
  $: pendingDeleteGroup = pendingGroupDeleteId ? groups.find((group) => group.id === pendingGroupDeleteId) ?? null : null;
  $: pendingReviewAcceptance = pendingReviewAcceptanceId
    ? items.find((item) => item.id === pendingReviewAcceptanceId) ?? null
    : null;
  $: if (hasHydrated, section, groupMode, sortedItems.length, editorItemId, sidebarCollapsed) {
    tick().then(() => updatePasswordTableOverflowHint());
  }
</script>

<header class="window-titlebar" data-tauri-drag-region>
  <span class="window-title" data-tauri-drag-region>InvisPod</span>
  {#if vaultStatus === "unlocked" && !lifecycleShielded && !lockBlockedMessage}
    <div class={`save-indicator ${savePhase}`} role="status" aria-live="polite">
      <span class="save-indicator-dot"></span>
      <span>
        {savePhase === "saved"
          ? "Saved"
          : savePhase === "saving"
            ? "Saving…"
            : savePhase === "unsaved"
              ? "Unsaved changes"
              : "Save failed"}
      </span>
      {#if savePhase === "failed"}
        <button type="button" on:click={retrySave}>Retry</button>
      {/if}
    </div>
  {/if}
</header>

{#if lifecycleShielded}
  <LifecycleShield />
{:else if vaultStatus === "loading"}
  <LockScreen
    loading
    {externalLinkError}
    onOpenPrivacy={() => openTrustedUrl(PRIVACY_POLICY_URL)}
    onOpenSupport={() => openTrustedUrl(SUPPORT_URL)}
  />
{:else if vaultStatus !== "unlocked"}
  <LockScreen
    {createMode}
    {lockBusy}
    {lockError}
    {restoreFileName}
    {restoreKind}
    {restoreError}
    {restoreBusy}
    {restorePreview}
    {strengthFromPassword}
    {statusFromStrength}
    {strengthLabel}
    bind:lockPassword
    bind:lockConfirmPassword
    bind:restorePassword
    bind:restoreConfirmPassword
    onUnlock={handleUnlockSubmit}
    onCancelOperation={cancelSecurityOperation}
    onSelectRestore={beginRestore}
    onReviewRestore={handleRestoreSubmit}
    onConfirmRestore={confirmRestore}
    onCancelRestore={cancelRestore}
    {externalLinkError}
    onOpenPrivacy={() => openTrustedUrl(PRIVACY_POLICY_URL)}
    onOpenSupport={() => openTrustedUrl(SUPPORT_URL)}
  />
{:else if lockBlockedMessage}
  <SecurityCurtain
    message={lockBlockedMessage}
    {saveError}
    busy={lockRecoveryBusy}
    onRetry={retrySaveAndLock}
    onDiscard={lockAndDiscardUnsaved}
  />
{:else}
<main class:sidebar-collapsed={sidebarCollapsed} class="shell">
  <aside class="sidebar">
    <div class="brand">
      <div class="brand-identity">
        <BrandMark inverted />
        <div class="brand-copy">
          <div class="brand-name">InvisPod</div>
          <div class="brand-subtitle">Private vault</div>
        </div>
      </div>
      <button class="sidebar-toggle" type="button" on:click={toggleSidebar} aria-label={sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"} title={sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}>
        <svg aria-hidden="true" viewBox="0 0 20 20">
          <rect x="2.5" y="3" width="15" height="14" rx="3"></rect>
          <path d="M7 3v14"></path>
          <path class:collapsed={sidebarCollapsed} class="toggle-chevron" d="m12 7-3 3 3 3"></path>
        </svg>
      </button>
    </div>

    <div class="nav-section">
      <p class="nav-section-label">Vault</p>
      <nav class="nav" aria-label="Vault navigation">
        <button type="button" class:active={section === "passwords"} on:click={() => setSection("passwords")} title="Passwords">
          <span class="nav-icon" aria-hidden="true">
            <svg viewBox="0 0 24 24">
              <circle cx="8.5" cy="11.5" r="4.5"></circle>
              <path d="m12.3 14.2 8.2 0"></path>
              <path d="M17.5 14.2v3"></path>
              <path d="M20.5 14.2v2"></path>
            </svg>
          </span>
          <span class="nav-text">Passwords</span>
          <span class="badge">{items.length}</span>
        </button>
        <button type="button" class:active={section === "main"} on:click={() => setSection("main")} title="Add New">
          <span class="nav-icon" aria-hidden="true">
            <svg viewBox="0 0 24 24">
              <rect x="3.5" y="3.5" width="17" height="17" rx="5"></rect>
              <path d="M12 8v8"></path>
              <path d="M8 12h8"></path>
            </svg>
          </span>
          <span class="nav-text">Add New</span>
        </button>
        <button type="button" class:active={section === "groups"} on:click={() => setSection("groups")} title="Groups">
          <span class="nav-icon" aria-hidden="true">
            <svg viewBox="0 0 24 24">
              <path d="M3.5 7.5h6l1.8 2h9.2v8.2a2.3 2.3 0 0 1-2.3 2.3H5.8a2.3 2.3 0 0 1-2.3-2.3V7.5Z"></path>
              <path d="M3.5 7.5V6.3A2.3 2.3 0 0 1 5.8 4h3.7l1.8 2h6.9a2.3 2.3 0 0 1 2.3 2.3v1.2"></path>
            </svg>
          </span>
          <span class="nav-text">Groups</span>
          <span class="badge">{totalGroups}</span>
        </button>
        <button
          type="button"
          class:active={section === "review"}
          on:click={openReview}
          title="Review"
          aria-label={`Review, ${flaggedCount} ${flaggedCount === 1 ? "item" : "items"} pending`}
        >
          <span class="nav-icon" aria-hidden="true">
            <svg viewBox="0 0 24 24">
              <path d="M12 3.5 19 6v5.2c0 4.5-2.8 7.6-7 9.3-4.2-1.7-7-4.8-7-9.3V6l7-2.5Z"></path>
              <path d="m9.2 12.2 1.8 1.8 3.9-4"></path>
            </svg>
          </span>
          <span class="nav-text">Review</span>
          {#if flaggedCount > 0}<span class="badge attention-badge">{flaggedCount}</span>{/if}
        </button>
        <button type="button" class:active={section === "settings"} on:click={() => setSection("settings")} title="Settings">
          <span class="nav-icon" aria-hidden="true">
            <svg viewBox="0 0 24 24">
              <path d="M4 7h9"></path>
              <path d="M17 7h3"></path>
              <circle cx="15" cy="7" r="2"></circle>
              <path d="M4 17h3"></path>
              <path d="M11 17h9"></path>
              <circle cx="9" cy="17" r="2"></circle>
            </svg>
          </span>
          <span class="nav-text">Settings</span>
        </button>
      </nav>
    </div>

    <div class="sidebar-footer" aria-label="Vault security">
      <button class="vault-status" type="button" on:click={openReview} aria-label={`Open Review, ${flaggedCount} pending`}>
        <div class="profile-dot" aria-hidden="true">
          <svg viewBox="0 0 24 24">
            <path d="M12 3.5 19 6v5.2c0 4.5-2.8 7.6-7 9.3-4.2-1.7-7-4.8-7-9.3V6l7-2.5Z"></path>
            <path d="m9.2 12.2 1.8 1.8 3.9-4"></path>
          </svg>
        </div>
        <div class="footer-copy">
          <div class="footer-name">On-device vault</div>
          <div class:attention={flaggedCount > 0} class="footer-note">
            <span class="status-dot"></span>
            {flaggedCount === 0
              ? "All items look good"
              : `${flaggedCount} ${flaggedCount === 1 ? "item needs" : "items need"} review`}
          </div>
        </div>
      </button>
      <button class="lock-button" type="button" on:click={handleManualLock} title="Lock vault">
        <svg aria-hidden="true" viewBox="0 0 24 24">
          <rect x="5" y="10" width="14" height="10" rx="3"></rect>
          <path d="M8.5 10V7.5a3.5 3.5 0 0 1 7 0V10"></path>
        </svg>
        <span class="lock-button-label">Lock vault</span>
      </button>
    </div>
  </aside>

  <section class="workspace" bind:this={workspaceElement}>
    {#if section === "settings"}
      <header class="workspace-header">
        <div>
          <p class="eyebrow">InvisPod</p>
          <h1>Settings</h1>
          <p class="header-copy">
            Control backup exports and the everyday behavior of InvisPod on this machine.
          </p>
        </div>
        <div class="header-pills">
          <span>{items.length} passwords</span>
          <span>{activeGroupCount} active groups</span>
        </div>
      </header>
    {/if}

    {#if section === "main"}
      <div class="main-layout">
        <section class="grid two-up">
          <article class="panel">
            <div class="panel-header compact">
              <div>
                <p class="eyebrow">{editorItemId ? "Edit Password" : "Add New Password"}</p>
              </div>
              {#if editorItemId}
                <button class="secondary-button" type="button" on:click={beginCreatePassword}>New entry</button>
              {/if}
            </div>

            <div class="form-grid">
              <label class="field-stack">
                <span>Name</span>
                <input class="input" bind:value={entryName} placeholder="Personal Email" />
              </label>
              <label class="field-stack">
                <span>Username</span>
                <input class="input" bind:value={entryUsername} placeholder="hello@example.com" />
              </label>
              <label class="field-stack">
                <span>Category</span>
                <input class="input" bind:value={entryCategory} placeholder="Core" />
              </label>
              <label class="field-stack">
                <span>Group</span>
                <select class="input" bind:value={entryGroupId}>
                  <option value="">Ungrouped</option>
                  {#each groups as group}
                    <option value={group.id}>{group.name}</option>
                  {/each}
                </select>
              </label>
            </div>

            <label class="field-stack">
              <span>Password</span>
              <input class="input" type="password" autocomplete="off" bind:value={entryPassword} placeholder="Paste or generate a password" />
            </label>

            {#if settings.showStrengthFeedback && entryPassword}
              <div class="feedback-card">
                <span class={`strength-pill ${statusFromStrength(editorStrength)}`}>{strengthLabel(editorStrength)}</span>
                <span>{editorStrength}% strength score for this password.</span>
              </div>
            {/if}

            <CustomFieldsEditor bind:fields={entryCustomFields} />

            <div class="button-row top-gap">
              <button class="primary-button" type="button" on:click={savePassword}>
                {editorItemId ? "Save changes" : "Add password"}
              </button>
              <button class="secondary-button" type="button" on:click={() => setSection("passwords")}>
                Open passwords
              </button>
              {#if editorItemId}
                <button class="secondary-button" type="button" on:click={resetEditor}>Cancel edit</button>
              {/if}
            </div>
          </article>

          <article class="panel">
            <div class="panel-header compact">
              <div>
                <p class="eyebrow">Generate Hard Password</p>
              </div>
            </div>

            <div class="form-grid">
              <label class="field-stack">
                <span>Password length</span>
                <input class="input" type="number" min="12" max="64" bind:value={generatorLength} />
              </label>
              <label class="field-stack">
                <span>Special characters</span>
                <select class="input" bind:value={generatorMode} on:change={refreshGeneratedPassword}>
                  <option value="with-symbols">Allow special characters</option>
                  <option value="letters-numbers">Letters and numbers only</option>
                </select>
              </label>
            </div>

            <div class="generated-box">
              <code>{generatedPassword}</code>
            </div>

            <div class="button-row top-gap">
              <button class="primary-button" type="button" on:click={generatePassword}>Generate password</button>
              <button class="secondary-button" type="button" on:click={() => copyText(generatedPassword, "generator")}>
                Copy generated
              </button>
              <button class="secondary-button" type="button" on:click={useGeneratedPassword}>Use in editor</button>
            </div>

            {#if generatorFeedback}
              <p class="feedback-line">{generatorFeedback}</p>
            {/if}
          </article>
        </section>
      </div>
    {:else if section === "review"}
      <div class="review-layout">
        <section class="review-topbar">
          <div class="review-heading">
            <p class="eyebrow">Vault checkup</p>
            <h2>Review</h2>
            <p>Review passwords that deserve a second look—privately, on this Mac.</p>
          </div>
          <div class="review-progress-card" aria-label={`${reviewProgress}% of current weak and fair passwords reviewed`}>
            <div class="review-progress-copy">
              <span>{flaggedCount === 0 ? "Queue complete" : `${flaggedCount} remaining`}</span>
              <strong>{reviewProgress}%</strong>
            </div>
            <div class="review-progress-track" aria-hidden="true">
              <span style={`width: ${reviewProgress}%`}></span>
            </div>
          </div>
        </section>

        {#if reviewItems.length === 0}
          <section class="review-complete">
            <div class="review-complete-mark" aria-hidden="true">
              <svg viewBox="0 0 24 24">
                <path d="M12 3.5 19 6v5.2c0 4.5-2.8 7.6-7 9.3-4.2-1.7-7-4.8-7-9.3V6l7-2.5Z"></path>
                <path d="m9.2 12.2 1.8 1.8 3.9-4"></path>
              </svg>
            </div>
            <p class="eyebrow">Quiet vault</p>
            <h3 tabindex="-1" bind:this={reviewItemHeading}>Review complete</h3>
            <p>No passwords currently need your attention.</p>
            <div class="button-row">
              <button class="primary-button" type="button" on:click={() => setSection("main")}>Add new password</button>
              <button class="secondary-button" type="button" on:click={() => setSection("passwords")}>Open all passwords</button>
            </div>
          </section>
        {:else}
          <section class="review-controls" aria-label="Review filters">
            <div class="review-filter-row" role="group" aria-label="Risk filter">
              <button aria-pressed={reviewFilter === "all"} class:active={reviewFilter === "all"} type="button" on:click={() => setReviewFilter("all")}>All <span>{reviewItems.length}</span></button>
              <button aria-pressed={reviewFilter === "weak"} class:active={reviewFilter === "weak"} type="button" on:click={() => setReviewFilter("weak")}>Weak <span>{reviewItems.filter((item) => item.status === "alert").length}</span></button>
              <button aria-pressed={reviewFilter === "fair"} class:active={reviewFilter === "fair"} type="button" on:click={() => setReviewFilter("fair")}>Fair <span>{reviewItems.filter((item) => item.status === "watch").length}</span></button>
            </div>
            <label class="review-search">
              <span class="sr-only">Search review queue</span>
              <input
                class="input"
                bind:value={reviewSearch}
                on:input={closeReviewEditor}
                placeholder="Search name, username, category, or group"
              />
            </label>
          </section>

          {#if reviewVisibleItems.length === 0}
            <section class="empty-state review-empty">
              <h3>No matching review items</h3>
              <p>Try another filter or clear the search.</p>
              <button class="secondary-button" type="button" on:click={() => { reviewSearch = ""; setReviewFilter("all"); }}>Show all pending items</button>
            </section>
          {:else}
            <section class="review-workspace">
              <aside class="review-queue" aria-label="Review queue">
                <div class="review-queue-label">Review queue</div>
                <div class="review-queue-list">
                  {#each reviewVisibleItems as item}
                    <button
                      class:active={currentReviewItem?.id === item.id}
                      class={`review-queue-item ${item.status}`}
                      type="button"
                      on:click={() => selectReviewItem(item.id)}
                      aria-current={currentReviewItem?.id === item.id ? "true" : undefined}
                    >
                      <span class="review-risk-dot" aria-hidden="true"></span>
                      <span class="review-queue-copy">
                        <strong>{item.name}</strong>
                        <span>{item.username}</span>
                      </span>
                      <span class={`strength-pill ${item.status}`}>{item.strength}%</span>
                    </button>
                  {/each}
                </div>
              </aside>

              {#if currentReviewItem}
                <article class="review-detail">
                  <div class="review-detail-heading">
                    <div>
                      <p class="eyebrow">Current item</p>
                      <h3 tabindex="-1" bind:this={reviewItemHeading}>{currentReviewItem.name}</h3>
                      <p>{currentReviewItem.username}</p>
                    </div>
                    <div class={`review-severity ${currentReviewItem.status}`}>
                      <span>{currentReviewItem.status === "alert" ? "Weak password" : "Fair password"}</span>
                      <strong>{currentReviewItem.strength}%</strong>
                    </div>
                  </div>

                  <div class={`review-reason ${currentReviewItem.status}`}>
                    <span class="review-reason-icon" aria-hidden="true">!</span>
                    <div>
                      <strong>Why it is here</strong>
                      <p>Password strength is below Strong. InvisPod checks this locally and does not send the password anywhere.</p>
                    </div>
                  </div>

                  {#if editorItemId === currentReviewItem.id}
                    <div class="review-editor">
                      <div class="form-grid">
                        <label class="field-stack">
                          <span>Name</span>
                          <input class="input" bind:value={entryName} />
                        </label>
                        <label class="field-stack">
                          <span>Username</span>
                          <input class="input" bind:value={entryUsername} />
                        </label>
                        <label class="field-stack">
                          <span>Category</span>
                          <input class="input" bind:value={entryCategory} />
                        </label>
                        <label class="field-stack">
                          <span>Group</span>
                          <select class="input" bind:value={entryGroupId}>
                            <option value="">Ungrouped</option>
                            {#each groups as group}<option value={group.id}>{group.name}</option>{/each}
                          </select>
                        </label>
                      </div>
                      <label class="field-stack">
                        <span>Password</span>
                        <input class="input" type="password" autocomplete="off" bind:value={entryPassword} />
                      </label>
                      {#if entryPassword}
                        <div class="feedback-card">
                          <span class={`strength-pill ${statusFromStrength(editorStrength)}`}>{strengthLabel(editorStrength)}</span>
                          <span>{editorStrength}% strength score for this password.</span>
                        </div>
                      {/if}
                      <div class="review-generator">
                        <label class="field-stack">
                          <span>Generator length</span>
                          <input class="input" type="number" min="12" max="64" bind:value={generatorLength} />
                        </label>
                        <button class="secondary-button" type="button" on:click={generatePassword}>Generate</button>
                        <button class="secondary-button" type="button" on:click={useGeneratedPassword}>Use generated</button>
                      </div>
                      <div class="generated-box review-generated"><code>{generatedPassword}</code></div>
                      <CustomFieldsEditor bind:fields={entryCustomFields} />

                      <div class="button-row top-gap">
                        <button class="primary-button" type="button" on:click={savePassword}>Save improvement</button>
                        <button class="secondary-button" type="button" on:click={closeReviewEditor}>Cancel</button>
                      </div>
                    </div>
                  {:else}
                    <dl class="review-facts">
                      <div>
                        <dt>Password</dt>
                        <dd class="review-password-value">
                          <code>{reviewRevealPassword ? currentReviewItem.password : mask(currentReviewItem.password)}</code>
                          <span class="button-row compact">
                            <button class="secondary-button small" type="button" on:click={() => (reviewRevealPassword = !reviewRevealPassword)}>
                              {reviewRevealPassword ? "Hide" : "Reveal"}
                            </button>
                            <button class="secondary-button small" type="button" on:click={() => copyText(currentReviewItem.password, "copy")}>Copy</button>
                          </span>
                        </dd>
                      </div>
                      {#each currentReviewItem.customFields as field (field.id)}
                        <div>
                          <dt>{field.label}</dt>
                          <dd class="review-password-value">
                            <span class="custom-field-value">{field.value}</span>
                            <span class="button-row compact">
                              <button class="secondary-button small" type="button" aria-label={`Copy ${field.label}`} on:click={() => copyText(field.value, "copy")}>Copy</button>
                            </span>
                          </dd>
                        </div>
                      {/each}
                      <div><dt>Category</dt><dd>{currentReviewItem.category}</dd></div>
                      <div><dt>Group</dt><dd>{getGroup(currentReviewItem.groupId)?.name ?? "Ungrouped"}</dd></div>
                      <div><dt>Updated</dt><dd>{formatDate(currentReviewItem.updatedAt)}</dd></div>
                    </dl>

                    <div class="review-actions">
                      <button class="primary-button" type="button" on:click={() => beginReviewEdit(currentReviewItem)}>Improve password</button>
                      <button
                        class="secondary-button accept-risk-button"
                        bind:this={acceptRiskButton}
                        type="button"
                        on:click={() => requestAcceptReviewRisk(currentReviewItem.id)}
                      >Accept current risk</button>
                      <button class="review-skip-button" type="button" on:click={skipReviewItem} disabled={reviewVisibleItems.length < 2}>Skip for now</button>
                    </div>
                  {/if}

                  {#if reviewFeedback}<p class="feedback-line review-feedback" role="status">{reviewFeedback}</p>{/if}
                  {#if copyFeedback}<p class="feedback-line review-feedback" role="status">{copyFeedback}</p>{/if}
                </article>
              {/if}
            </section>
          {/if}
        {/if}
      </div>
    {:else if section === "passwords"}
      <div class="passwords-layout">
        <section class="management-topbar">
          <div class="management-heading">
            <p class="eyebrow">Your private index</p>
            <h2>Passwords</h2>
            <p>Find, sort, and update every credential in one place.</p>
          </div>
          <div class="management-pills">
            <span>{sortedItems.length} visible</span>
            <span>{activeGroupCount} active groups</span>
          </div>
        </section>

        <section class="panel controls-panel">
          <div class="filters-grid">
            <label class="field-stack">
              <span>Search</span>
              <input class="input" bind:value={managementSearch} placeholder="Filter passwords across the vault" />
            </label>
            <label class="field-stack">
              <span>Sort by</span>
              <select class="input" bind:value={sortKey}>
                <option value="created-desc">Newest first</option>
                <option value="created-asc">Oldest first</option>
                <option value="updated-desc">Recently updated</option>
                <option value="name-asc">Name A-Z</option>
                <option value="strength-desc">Strength high to low</option>
                <option value="category-asc">Category A-Z</option>
              </select>
            </label>
            <label class="field-stack">
              <span>Display</span>
              <select class="input" bind:value={groupMode}>
                <option value="flat">Flat list</option>
                <option value="grouped">Grouped by group</option>
              </select>
            </label>
          </div>
        </section>

        <section class="grid passwords-grid">
          <article class="panel wide-panel password-list-panel">
            <div class="panel-header">
              <div>
                <h3>{groupMode === "flat" ? "All Items" : "Grouped view"}</h3>
              </div>
              <span class="header-chip">{sortedItems.length} visible</span>
            </div>

            {#if groupMode === "flat"}
              <div class="table-scroll-frame">
                <div
                  bind:this={passwordTableWrap}
                  class="table-wrap"
                  on:scroll={updatePasswordTableOverflowHint}
                >
                  <table class="vault-table">
                  <thead>
                    <tr>
                      <th>Name</th>
                      <th>Username</th>
                      <th>Category</th>
                      <th>Group</th>
                      <th>Updated</th>
                      <th>Strength</th>
                      <th>Actions</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each sortedItems as item}
                      <tr>
                        <td><div class="table-cell-copy table-name" title={item.name}>{item.name}</div></td>
                        <td><div class="table-cell-copy" title={item.username}>{item.username}</div></td>
                        <td><div class="table-cell-copy" title={item.category}>{item.category}</div></td>
                        <td>
                          <select class="table-select" value={item.groupId ?? ""} on:change={(event) => updateItemGroupFromEvent(item.id, event)}>
                            <option value="">Ungrouped</option>
                            {#each groups as group}
                              <option value={group.id}>{group.name}</option>
                            {/each}
                          </select>
                        </td>
                        <td>{formatDate(item.updatedAt)}</td>
                        <td><span class={`strength-pill ${item.status}`}>{item.strength}%</span></td>
                        <td>
                          <div class="table-actions">
                            <button class="secondary-button small" type="button" on:click={() => beginInlineEditPassword(item)}>Edit</button>
                            {#if item.customFields.length > 0}
                              <button class="secondary-button small" type="button" aria-expanded={expandedItemId === item.id} on:click={() => toggleItemDetails(item.id)}>Fields ({item.customFields.length})</button>
                            {/if}
                            <button class="secondary-button small" type="button" on:click={() => copyText(item.password, "copy")}>Copy</button>
                            <button class="danger-button small" type="button" on:click={() => requestDeletePassword(item.id)}>Delete</button>
                          </div>
                        </td>
                      </tr>
                      {#if expandedItemId === item.id && editorItemId !== item.id && item.customFields.length > 0}
                        <tr class="inline-edit-row">
                          <td class="inline-edit-cell" colspan="7">
                            <CustomFieldsList fields={item.customFields} onCopy={(value) => copyText(value, "copy")} />
                          </td>
                        </tr>
                      {/if}
                      {#if editorItemId === item.id}
                        <tr class="inline-edit-row">
                          <td class="inline-edit-cell" colspan="7">
                            <div class="inline-edit-panel">
                              <div class="panel-header compact">
                                <div>
                                  <p class="eyebrow">Edit Password</p>
                                </div>
                              </div>

                              <div class="form-grid">
                                <label class="field-stack">
                                  <span>Name</span>
                                  <input class="input" bind:value={entryName} placeholder="Personal Email" />
                                </label>
                                <label class="field-stack">
                                  <span>Username</span>
                                  <input class="input" bind:value={entryUsername} placeholder="hello@example.com" />
                                </label>
                                <label class="field-stack">
                                  <span>Category</span>
                                  <input class="input" bind:value={entryCategory} placeholder="Core" />
                                </label>
                                <label class="field-stack">
                                  <span>Group</span>
                                  <select class="input" bind:value={entryGroupId}>
                                    <option value="">Ungrouped</option>
                                    {#each groups as group}
                                      <option value={group.id}>{group.name}</option>
                                    {/each}
                                  </select>
                                </label>
                              </div>

                              <label class="field-stack">
                                <span>Password</span>
                                <input class="input" type="password" autocomplete="off" bind:value={entryPassword} placeholder="Paste or generate a password" />
                              </label>

                              {#if settings.showStrengthFeedback && entryPassword}
                                <div class="feedback-card">
                                  <span class={`strength-pill ${statusFromStrength(editorStrength)}`}>{strengthLabel(editorStrength)}</span>
                                  <span>{editorStrength}% strength score for this password.</span>
                                </div>
                              {/if}

                              <CustomFieldsEditor bind:fields={entryCustomFields} />

                              <div class="button-row top-gap">
                                <button class="primary-button" type="button" on:click={savePassword}>Save changes</button>
                                <button class="secondary-button" type="button" on:click={resetEditor}>Cancel</button>
                              </div>
                            </div>
                          </td>
                        </tr>
                      {/if}
                    {/each}
                  </tbody>
                  </table>
                </div>
                {#if showPasswordTableOverflowHint}
                  <div aria-hidden="true" class="table-overflow-hint">
                    <span class="table-overflow-hint-glyph">&gt;</span>
                  </div>
                {/if}
              </div>
            {:else}
              <div class="grouped-stack">
                {#each groupedItems as entry}
                  <section class="group-block">
                    <div class="group-block-header">
                      <div>
                        <div class="card-title">{entry.group.name}</div>
                        <div class="card-subtitle">{entry.group.description || "No description"}</div>
                      </div>
                      <span class="header-chip">{entry.items.length}</span>
                    </div>

                    {#if entry.items.length === 0}
                      <div class="empty-state small">No passwords assigned to this group.</div>
                    {:else}
                      <div class="mini-table">
                        {#each entry.items as item}
                          <div class="mini-row">
                            <div class="mini-row-main">
                              <div class="table-name">{item.name}</div>
                              <div class="card-subtitle">{item.username}</div>
                            </div>
                            <div class="mini-row-side rich">
                              <span>{item.category}</span>
                              <span class={`strength-pill ${item.status}`}>{item.strength}%</span>
                              <select class="table-select mini-select" value={item.groupId ?? ""} on:change={(event) => updateItemGroupFromEvent(item.id, event)}>
                                <option value="">Ungrouped</option>
                                {#each groups as group}
                                  <option value={group.id}>{group.name}</option>
                                {/each}
                              </select>
                              <div class="table-actions">
                                <button class="secondary-button small" type="button" on:click={() => beginInlineEditPassword(item)}>Edit</button>
                                {#if item.customFields.length > 0}
                                  <button class="secondary-button small" type="button" aria-expanded={expandedItemId === item.id} on:click={() => toggleItemDetails(item.id)}>Fields ({item.customFields.length})</button>
                                {/if}
                                <button class="secondary-button small" type="button" on:click={() => copyText(item.password, "copy")}>Copy</button>
                                <button class="danger-button small" type="button" on:click={() => requestDeletePassword(item.id)}>Delete</button>
                              </div>
                            </div>
                          </div>
                          {#if expandedItemId === item.id && editorItemId !== item.id && item.customFields.length > 0}
                            <CustomFieldsList fields={item.customFields} onCopy={(value) => copyText(value, "copy")} />
                          {/if}
                          {#if editorItemId === item.id}
                            <div class="inline-edit-panel inline-edit-panel-grouped">
                              <div class="panel-header compact">
                                <div>
                                  <p class="eyebrow">Edit Password</p>
                                </div>
                              </div>

                              <div class="form-grid">
                                <label class="field-stack">
                                  <span>Name</span>
                                  <input class="input" bind:value={entryName} placeholder="Personal Email" />
                                </label>
                                <label class="field-stack">
                                  <span>Username</span>
                                  <input class="input" bind:value={entryUsername} placeholder="hello@example.com" />
                                </label>
                                <label class="field-stack">
                                  <span>Category</span>
                                  <input class="input" bind:value={entryCategory} placeholder="Core" />
                                </label>
                                <label class="field-stack">
                                  <span>Group</span>
                                  <select class="input" bind:value={entryGroupId}>
                                    <option value="">Ungrouped</option>
                                    {#each groups as group}
                                      <option value={group.id}>{group.name}</option>
                                    {/each}
                                  </select>
                                </label>
                              </div>

                              <label class="field-stack">
                                <span>Password</span>
                                <input class="input" type="password" autocomplete="off" bind:value={entryPassword} placeholder="Paste or generate a password" />
                              </label>

                              {#if settings.showStrengthFeedback && entryPassword}
                                <div class="feedback-card">
                                  <span class={`strength-pill ${statusFromStrength(editorStrength)}`}>{strengthLabel(editorStrength)}</span>
                                  <span>{editorStrength}% strength score for this password.</span>
                                </div>
                              {/if}

                              <CustomFieldsEditor bind:fields={entryCustomFields} />

                              <div class="button-row top-gap">
                                <button class="primary-button" type="button" on:click={savePassword}>Save changes</button>
                                <button class="secondary-button" type="button" on:click={resetEditor}>Cancel</button>
                              </div>
                            </div>
                          {/if}
                        {/each}
                      </div>
                    {/if}
                  </section>
                {/each}

                <section class="group-block">
                  <div class="group-block-header">
                    <div>
                      <div class="card-title">Ungrouped</div>
                      <div class="card-subtitle">Passwords that still need a home</div>
                    </div>
                    <span class="header-chip">{ungroupedItems.length}</span>
                  </div>

                  {#if ungroupedItems.length === 0}
                    <div class="empty-state small">Every password is already assigned to a group.</div>
                  {:else}
                    <div class="mini-table">
                      {#each ungroupedItems as item}
                        <div class="mini-row">
                          <div class="mini-row-main">
                            <div class="table-name">{item.name}</div>
                            <div class="card-subtitle">{item.username}</div>
                          </div>
                          <div class="mini-row-side rich">
                            <span>{item.category}</span>
                            <span class={`strength-pill ${item.status}`}>{item.strength}%</span>
                            <select class="table-select mini-select" value={item.groupId ?? ""} on:change={(event) => updateItemGroupFromEvent(item.id, event)}>
                              <option value="">Ungrouped</option>
                              {#each groups as group}
                                <option value={group.id}>{group.name}</option>
                              {/each}
                            </select>
                            <div class="table-actions">
                              <button class="secondary-button small" type="button" on:click={() => beginInlineEditPassword(item)}>Edit</button>
                              {#if item.customFields.length > 0}
                                <button class="secondary-button small" type="button" aria-expanded={expandedItemId === item.id} on:click={() => toggleItemDetails(item.id)}>Fields ({item.customFields.length})</button>
                              {/if}
                              <button class="secondary-button small" type="button" on:click={() => copyText(item.password, "copy")}>Copy</button>
                              <button class="danger-button small" type="button" on:click={() => requestDeletePassword(item.id)}>Delete</button>
                            </div>
                          </div>
                        </div>
                        {#if expandedItemId === item.id && editorItemId !== item.id && item.customFields.length > 0}
                          <CustomFieldsList fields={item.customFields} onCopy={(value) => copyText(value, "copy")} />
                        {/if}
                        {#if editorItemId === item.id}
                          <div class="inline-edit-panel inline-edit-panel-grouped">
                            <div class="panel-header compact">
                              <div>
                                <p class="eyebrow">Edit Password</p>
                              </div>
                            </div>

                            <div class="form-grid">
                              <label class="field-stack">
                                <span>Name</span>
                                <input class="input" bind:value={entryName} placeholder="Personal Email" />
                              </label>
                              <label class="field-stack">
                                <span>Username</span>
                                <input class="input" bind:value={entryUsername} placeholder="hello@example.com" />
                              </label>
                              <label class="field-stack">
                                <span>Category</span>
                                <input class="input" bind:value={entryCategory} placeholder="Core" />
                              </label>
                              <label class="field-stack">
                                <span>Group</span>
                                <select class="input" bind:value={entryGroupId}>
                                  <option value="">Ungrouped</option>
                                  {#each groups as group}
                                    <option value={group.id}>{group.name}</option>
                                  {/each}
                                </select>
                              </label>
                            </div>

                            <label class="field-stack">
                              <span>Password</span>
                              <input class="input" type="password" autocomplete="off" bind:value={entryPassword} placeholder="Paste or generate a password" />
                            </label>

                            {#if settings.showStrengthFeedback && entryPassword}
                              <div class="feedback-card">
                                <span class={`strength-pill ${statusFromStrength(editorStrength)}`}>{strengthLabel(editorStrength)}</span>
                                <span>{editorStrength}% strength score for this password.</span>
                              </div>
                            {/if}

                            <CustomFieldsEditor bind:fields={entryCustomFields} />

                            <div class="button-row top-gap">
                              <button class="primary-button" type="button" on:click={savePassword}>Save changes</button>
                              <button class="secondary-button" type="button" on:click={resetEditor}>Cancel</button>
                            </div>
                          </div>
                        {/if}
                      {/each}
                    </div>
                  {/if}
                </section>
              </div>
            {/if}

            {#if copyFeedback}
              <p class="feedback-line top-gap">{copyFeedback}</p>
            {/if}
          </article>
        </section>
      </div>
    {:else if section === "groups"}
      <div class="groups-layout">
        <section class="groups-topbar">
          <div class="groups-heading">
            <p class="eyebrow">Shape your vault</p>
            <h2>Groups</h2>
            <p>Give every password a clear, quiet place to live.</p>
          </div>
          <div class="management-pills">
            <span>{items.length} passwords</span>
            <span>{activeGroupCount} active groups</span>
          </div>
        </section>

        <section class="grid groups-grid">
          <article class="panel">
            <div class="panel-header compact">
              <div>
                <h3>Create group</h3>
              </div>
            </div>

            <form class="group-create-form" on:submit|preventDefault={createGroup}>
              <label class="field-stack">
                <span>Group name</span>
                <input class="input" bind:value={newGroupName} placeholder="Office" />
              </label>
              <label class="field-stack group-create-description">
                <span>Description</span>
                <input class="input" bind:value={newGroupDescription} placeholder="Shared office credentials" />
              </label>
              <div class="group-create-actions">
                <button class="primary-button" type="submit">Create group</button>
              </div>
            </form>
          </article>

          <article class="panel">
            <div class="panel-header">
              <div>
                <h3>All groups</h3>
              </div>
              <span class="header-chip">{groups.length} groups</span>
            </div>

            <div class="group-manager group-manager-list">
              {#each groups as group}
                <div class="group-manager-item">
                  {#if editingGroupId === group.id}
                    <div class="field-stack">
                      <span>Group name</span>
                      <input class="input" bind:value={editingGroupName} />
                    </div>
                    <div class="field-stack">
                      <span>Description</span>
                      <input class="input" bind:value={editingGroupDescription} />
                    </div>
                    <div class="button-row">
                      <button class="primary-button" type="button" on:click={saveGroupRename}>Save</button>
                      <button class="secondary-button" type="button" on:click={cancelGroupRename}>Cancel</button>
                    </div>
                  {:else}
                    <div class="group-manager-top">
                      <div>
                        <div class="card-title">{group.name}</div>
                        <div class="card-subtitle">{group.description || "No description"}</div>
                      </div>
                      <span class="header-chip">{items.filter((item) => item.groupId === group.id).length}</span>
                    </div>
                    <div class="group-manager-meta">Created {formatDate(group.createdAt)}</div>
                    <div class="button-row">
                      <button class="secondary-button" type="button" on:click={() => startRenameGroup(group)}>Rename</button>
                      <button class="danger-button" type="button" on:click={() => requestDeleteGroup(group.id)}>Delete</button>
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          </article>
        </section>
      </div>
    {:else}
      <div class="settings-layout">
        <section class="grid two-up">
          <div class="settings-column-stack">
            <article class="panel">
              <div class="panel-header">
                <div>
                  <p class="eyebrow">Backup</p>
                  <h3>Export all vault data</h3>
                </div>
              </div>

              <p class="settings-copy">
                Export every password, every group, and your portable settings into an encrypted InvisPod backup.
              </p>

              <div class="settings-meta">
                <div class="settings-stat">
                  <span class="metric-label">Passwords</span>
                  <strong>{items.length}</strong>
                </div>
                <div class="settings-stat">
                  <span class="metric-label">Groups</span>
                  <strong>{groups.length}</strong>
                </div>
                <div class="settings-stat">
                  <span class="metric-label">Format</span>
                  <strong>Encrypted .kpbak</strong>
                </div>
              </div>

              <label class="field-stack top-gap">
                <span>Backup file prefix</span>
                <input class="input" bind:value={settings.backupFilePrefix} placeholder="invispod-backup" />
              </label>

              <div class="button-row top-gap">
                <button class="primary-button" type="button" on:click={exportBackup}>Export backup</button>
              </div>

              {#if backupFeedback}
                <p class="feedback-line">{backupFeedback}</p>
              {/if}
            </article>

            <article class="panel">
              <div class="panel-header">
                <div>
                  <p class="eyebrow">Security</p>
                  <h3>Change master password</h3>
                </div>
              </div>

              <p class="settings-copy">
                Change the master password that encrypts and protects your local vault database.
              </p>

              <form class="settings-form" on:submit|preventDefault={handleChangePasswordSubmit}>
                <label class="field-stack">
                  <span>Current master password</span>
                  <input class="input" type="password" bind:value={currentMasterPassword} disabled={changePasswordBusy} />
                </label>

                <label class="field-stack top-gap">
                  <span>New master password</span>
                  <input class="input" type="password" bind:value={newMasterPassword} disabled={changePasswordBusy} />
                </label>

                {#if newMasterPassword}
                  <div class="feedback-card">
                    <span class={`strength-pill ${statusFromStrength(strengthFromPassword(newMasterPassword))}`}>
                      {strengthLabel(strengthFromPassword(newMasterPassword))}
                    </span>
                    <span>{strengthFromPassword(newMasterPassword)}% strength for your new master password.</span>
                  </div>
                {/if}

                <label class="field-stack top-gap">
                  <span>Confirm new password</span>
                  <input class="input" type="password" bind:value={confirmNewMasterPassword} disabled={changePasswordBusy} />
                </label>

                {#if changePasswordError}
                  <p class="lock-error top-gap">{changePasswordError}</p>
                {/if}

                {#if changePasswordSuccess}
                  <p class="feedback-line success-line top-gap">{changePasswordSuccess}</p>
                {/if}

                <div class="button-row top-gap">
                  <button class="primary-button" type="submit" disabled={changePasswordBusy}>
                    {changePasswordBusy ? "Updating master password…" : "Update master password"}
                  </button>
                  {#if changePasswordBusy}
                    <button class="secondary-button" type="button" on:click={cancelSecurityOperation}>
                      Cancel operation
                    </button>
                  {/if}
                </div>
              </form>
            </article>
          </div>

          <div class="settings-column-stack">
            <article class="panel">
              <div class="panel-header">
                <div>
                  <p class="eyebrow">Behavior</p>
                  <h3>Basic settings</h3>
                </div>
              </div>

              <div class="settings-list">
                <label class="settings-toggle">
                  <div>
                    <div class="card-title">Auto-copy generated passwords</div>
                    <div class="card-subtitle">Copy a newly generated password straight to the clipboard.</div>
                  </div>
                  <input type="checkbox" bind:checked={settings.autoCopyGeneratedPasswords} />
                </label>

                <label class="settings-toggle">
                  <div>
                    <div class="card-title">Confirm before delete</div>
                    <div class="card-subtitle">Show a confirmation dialog before deleting passwords or groups.</div>
                  </div>
                  <input type="checkbox" bind:checked={settings.confirmBeforeDelete} />
                </label>

                <label class="settings-toggle">
                  <div>
                    <div class="card-title">Reveal selected passwords by default</div>
                    <div class="card-subtitle">Open the selected password already revealed in the preview panel.</div>
                  </div>
                  <input type="checkbox" bind:checked={settings.revealSelectedPasswordsByDefault} />
                </label>

                <label class="settings-toggle">
                  <div>
                    <div class="card-title">Show strength feedback</div>
                    <div class="card-subtitle">Display strength hints for generated and edited passwords.</div>
                  </div>
                  <input type="checkbox" bind:checked={settings.showStrengthFeedback} />
                </label>

                <label class="field-stack">
                  <span>Default generator length</span>
                  <input class="input" type="number" min="12" max="64" bind:value={settings.defaultGeneratorLength} />
                </label>

                <label class="field-stack">
                  <span>Auto-lock after (minutes, 0 = disabled)</span>
                  <input class="input" type="number" min="0" max="120" bind:value={settings.autoLockMinutes} />
                </label>
              </div>
            </article>

            <article class="panel privacy-support-panel">
              <div class="panel-header">
                <div>
                  <p class="eyebrow">Privacy &amp; support</p>
                  <h3>Local means local</h3>
                </div>
                <span class="privacy-zero-chip"><span aria-hidden="true"></span>No data collected</span>
              </div>

              <p class="settings-copy">
                InvisPod has no account, analytics, advertising, or cloud service. Your vault stays encrypted on this Mac unless you explicitly export a backup.
              </p>

              <div class="privacy-facts" aria-label="InvisPod privacy summary">
                <div>
                  <span class="privacy-fact-index">01</span>
                  <div>
                    <strong>On-device vault</strong>
                    <span>Credentials and review status stay inside your encrypted local vault.</span>
                  </div>
                </div>
                <div>
                  <span class="privacy-fact-index">02</span>
                  <div>
                    <strong>User-controlled files</strong>
                    <span>Import and export happen only when you choose a file or destination.</span>
                  </div>
                </div>
                <div>
                  <span class="privacy-fact-index">03</span>
                  <div>
                    <strong>Clipboard care</strong>
                    <span>Copied passwords are cleared after expiry only if the clipboard still contains that value.</span>
                  </div>
                </div>
              </div>

              <div class="privacy-link-list">
                <button type="button" on:click={() => openTrustedUrl(PRIVACY_POLICY_URL)}>
                  <span>
                    <strong>Privacy Policy</strong>
                    <small>How InvisPod handles local vault data</small>
                  </span>
                  <span aria-hidden="true">↗</span>
                </button>
                <button type="button" on:click={() => openTrustedUrl(SUPPORT_URL)}>
                  <span>
                    <strong>Support &amp; data deletion</strong>
                    <small>Help, contact details, and removal steps</small>
                  </span>
                  <span aria-hidden="true">↗</span>
                </button>
                <button type="button" on:click={() => openTrustedUrl(SUPPORT_EMAIL_URL)}>
                  <span>
                    <strong>Email support</strong>
                    <small>frank.wong@cambtic.com</small>
                  </span>
                  <span aria-hidden="true">↗</span>
                </button>
              </div>

              {#if externalLinkError}
                <p class="lock-error top-gap" role="alert">{externalLinkError}</p>
              {/if}

              <div class="privacy-operator">
                <span>InvisPod {APP_VERSION} · Apache License 2.0</span>
                <span>Cambridge Technology Innovation Centre</span>
              </div>
            </article>
          </div>
        </section>
      </div>
    {/if}
  </section>
</main>
{/if}

{#if pendingReviewAcceptance}
  <div class="confirm-overlay">
    <div aria-labelledby="accept-risk-title" aria-modal="true" class="confirm-dialog" role="dialog" tabindex="-1" on:keydown={handleReviewDialogKeydown}>
      <p class="eyebrow">Accept current risk</p>
      <h3 id="accept-risk-title">Stop reminders for “{pendingReviewAcceptance.name}”?</h3>
      <p class="confirm-copy">
        This password will remain marked as weak. InvisPod will stop reminding you until the password changes.
      </p>
      <div class="button-row top-gap">
        <button class="primary-button" type="button" on:click={confirmAcceptReviewRisk}>Accept current risk</button>
        <button class="secondary-button" bind:this={reviewDialogCancelButton} type="button" on:click={closeAcceptReviewDialog}>Cancel</button>
      </div>
    </div>
  </div>
{/if}

{#if pendingDeletePassword}
  <div class="confirm-overlay">
    <div aria-labelledby="delete-password-title" aria-modal="true" class="confirm-dialog" role="dialog">
      <p class="eyebrow">Confirm Delete</p>
      <h3 id="delete-password-title">Delete "{pendingDeletePassword.name}"?</h3>
      <p class="confirm-copy">
        This password entry will be permanently removed from InvisPod. This action cannot be undone.
      </p>
      <div class="button-row top-gap">
        <button class="danger-button" type="button" on:click={confirmDeletePassword}>Delete password</button>
        <button class="secondary-button" type="button" on:click={closeDeletePasswordDialog}>Cancel</button>
      </div>
    </div>
  </div>
{/if}

{#if pendingDeleteGroup}
  <div class="confirm-overlay">
    <div aria-labelledby="delete-group-title" aria-modal="true" class="confirm-dialog" role="dialog">
      <p class="eyebrow">Confirm Delete</p>
      <h3 id="delete-group-title">Delete "{pendingDeleteGroup.name}"?</h3>
      <p class="confirm-copy">
        This will remove the group and move its passwords into <strong>Ungrouped</strong>. This action cannot be undone.
      </p>
      <div class="button-row top-gap">
        <button class="danger-button" type="button" on:click={confirmDeleteGroup}>Delete group</button>
        <button class="secondary-button" type="button" on:click={closeDeleteGroupDialog}>Cancel</button>
      </div>
    </div>
  </div>
{/if}
