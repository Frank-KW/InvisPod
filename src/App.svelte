<script lang="ts">
  import { onMount, onDestroy, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { zxcvbn, zxcvbnOptions } from "@zxcvbn-ts/core";
  import * as zxcvbnCommonPackage from "@zxcvbn-ts/language-common";

  zxcvbnOptions.setOptions({
    dictionary: { ...(zxcvbnCommonPackage.dictionary ?? {}) },
    graphs: zxcvbnCommonPackage.adjacencyGraphs
  });

  type Status = "ok" | "watch" | "alert";
  type Section = "main" | "passwords" | "groups" | "settings";
  type SortKey = "created-desc" | "created-asc" | "updated-desc" | "name-asc" | "strength-desc" | "category-asc";
  type GroupMode = "flat" | "grouped";
  type GeneratorMode = "with-symbols" | "letters-numbers";
  type VaultStatus = "loading" | "needs-create" | "locked" | "unlocked";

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

  const STORAGE_KEY_SETTINGS = "keeper.settings.v1";
  const STORAGE_KEY_SIDEBAR = "keeper.sidebar.collapsed";
  const VAULT_PAYLOAD_VERSION = 2;
  const symbols = "!@#$%^&*-_=+?";

  const initialGroups: VaultGroup[] = [
    {
      id: "group-email",
      name: "Email",
      description: "Inbox and communication accounts",
      createdAt: "2026-01-08T09:30:00.000Z"
    },
    {
      id: "group-office",
      name: "Office",
      description: "On-site access, devices, and workspace credentials",
      createdAt: "2026-01-14T10:15:00.000Z"
    }
  ];

  const initialItems: VaultItem[] = [
    {
      id: "demo-email",
      name: "Example Email",
      username: "user@example.com",
      password: "change-me-please",
      category: "Demo",
      groupId: "group-email",
      createdAt: "2026-02-01T08:40:00.000Z",
      updatedAt: "2026-02-01T08:40:00.000Z",
      strength: 0,
      status: "alert"
    },
    {
      id: "demo-app",
      name: "Example App",
      username: "demo",
      password: "replace-this-demo-value",
      category: "Demo",
      groupId: null,
      createdAt: "2026-01-19T11:05:00.000Z",
      updatedAt: "2026-01-19T11:05:00.000Z",
      strength: 0,
      status: "alert"
    }
  ];

  const initialSettings: AppSettings = {
    defaultGeneratorLength: 18,
    autoCopyGeneratedPasswords: false,
    confirmBeforeDelete: true,
    revealSelectedPasswordsByDefault: false,
    showStrengthFeedback: true,
    backupFilePrefix: "keeper-backup",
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

  const isValidVaultItem = (value: unknown): value is VaultItem => {
    if (!value || typeof value !== "object") return false;
    const item = value as VaultItem;
    return typeof item.id === "string" && typeof item.name === "string" && typeof item.password === "string";
  };

  const isValidVaultGroup = (value: unknown): value is VaultGroup => {
    if (!value || typeof value !== "object") return false;
    const group = value as VaultGroup;
    return typeof group.id === "string" && typeof group.name === "string";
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
        typeof candidate.backupFilePrefix === "string" && candidate.backupFilePrefix.trim()
          ? candidate.backupFilePrefix.trim()
          : initialSettings.backupFilePrefix,
      autoLockMinutes:
        typeof candidate.autoLockMinutes === "number" && candidate.autoLockMinutes >= 0
          ? Math.min(120, Math.floor(candidate.autoLockMinutes))
          : initialSettings.autoLockMinutes
    };
  };

  let section: Section = "main";
  let items = cloneItems();
  let groups = cloneGroups();
  let settings = cloneSettings();
  let hasHydrated = false;
  let sidebarCollapsed = false;
  let passwordTableWrap: HTMLDivElement | null = null;
  let showPasswordTableOverflowHint = false;

  let activeItemId = "";
  let revealPassword = false;
  let managementSearch = "";
  let mainSearchInput = "";
  let mainSearchQuery = "";
  let hasMainSearch = false;
  let sortKey: SortKey = "created-desc";
  let groupMode: GroupMode = "flat";

  let editorItemId: string | null = null;
  let entryName = "";
  let entryUsername = "";
  let entryCategory = "";
  let entryPassword = "";
  let entryGroupId = "";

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
  let createMode = false;
  let restoreFileName = "";
  let restoreFileContent = "";
  let restorePassword = "";
  let restoreError = "";
  let restoreBusy = false;
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let idleTimer: ReturnType<typeof setTimeout> | null = null;
  let activityHandler: ((event: Event) => void) | null = null;
  let lastActivityAt = 0;

  const ACTIVITY_THROTTLE_MS = 1000;
  const SAVE_DEBOUNCE_MS = 250;

  const getGroup = (groupId: string | null) => groups.find((group) => group.id === groupId) ?? null;

  const resetEditor = () => {
    editorItemId = null;
    entryName = "";
    entryUsername = "";
    entryCategory = "";
    entryPassword = "";
    entryGroupId = "";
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
  };

  const beginEditPassword = (item: VaultItem) => {
    loadEditorFromItem(item);
    section = "main";
  };

  const beginInlineEditPassword = (item: VaultItem) => {
    loadEditorFromItem(item);
  };

  const setSection = (next: Section) => {
    section = next;
    revealPassword = settings.revealSelectedPasswordsByDefault;
  };

  const toggleSidebar = () => {
    sidebarCollapsed = !sidebarCollapsed;
  };

  const selectItem = (itemId: string) => {
    activeItemId = itemId;
    revealPassword = settings.revealSelectedPasswordsByDefault;
  };

  const runMainSearch = () => {
    const term = mainSearchInput.trim();
    mainSearchQuery = term;
    hasMainSearch = term.length > 0;

    if (!hasMainSearch) {
      activeItemId = "";
      revealPassword = settings.revealSelectedPasswordsByDefault;
      return;
    }

    const nextResults = items.filter((item) => {
      const lowerTerm = term.toLowerCase();
      const groupName = getGroup(item.groupId)?.name.toLowerCase() ?? "";

      return (
        item.name.toLowerCase().includes(lowerTerm) ||
        item.username.toLowerCase().includes(lowerTerm) ||
        item.category.toLowerCase().includes(lowerTerm) ||
        groupName.includes(lowerTerm)
      );
    });

    if (!nextResults.some((item) => item.id === activeItemId)) {
      activeItemId = "";
      revealPassword = settings.revealSelectedPasswordsByDefault;
    }
  };

  const toggleSearchResult = (itemId: string) => {
    if (activeItemId === itemId) {
      activeItemId = "";
      revealPassword = settings.revealSelectedPasswordsByDefault;
      return;
    }

    selectItem(itemId);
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
    const password = entryPassword.trim();

    if (!name || !username || !password) return;

    const now = new Date().toISOString();
    const strength = strengthFromPassword(password);
    const status = statusFromStrength(strength);

    if (editorItemId) {
      items = items.map((item) =>
        item.id === editorItemId
          ? {
              ...item,
              name,
              username,
              password,
              category: entryCategory.trim() || "General",
              groupId: entryGroupId || null,
              updatedAt: now,
              strength,
              status
            }
          : item
      );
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
        status
      };

      items = [nextItem, ...items];
      activeItemId = nextItem.id;
    }

    revealPassword = settings.revealSelectedPasswordsByDefault;
    resetEditor();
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

  const serializeVaultPayload = () =>
    JSON.stringify({ version: VAULT_PAYLOAD_VERSION, groups, items });

  const applyVaultPayload = (json: string) => {
    try {
      const parsed = JSON.parse(json) as { groups?: unknown; items?: unknown };
      groups = Array.isArray(parsed.groups) ? parsed.groups.filter(isValidVaultGroup) : cloneGroups();
      items = Array.isArray(parsed.items) ? parsed.items.filter(isValidVaultItem) : cloneItems();
    } catch {
      groups = cloneGroups();
      items = cloneItems();
    }
  };

  const resetEphemeralVaultUiState = () => {
    activeItemId = "";
    revealPassword = false;
    managementSearch = "";
    mainSearchInput = "";
    mainSearchQuery = "";
    hasMainSearch = false;
    resetEditor();
    cancelGroupRename();
    pendingPasswordDeleteId = null;
    pendingGroupDeleteId = null;
    copyFeedback = "";
    backupFeedback = "";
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
    if (saveTimer === null) return;
    clearTimeout(saveTimer);
    saveTimer = null;
    try {
      await invoke("save_vault", { payload: serializeVaultPayload() });
    } catch (error) {
      console.error("Vault save failed", error);
    }
  };

  const scheduleVaultSave = () => {
    if (vaultStatus !== "unlocked") return;
    if (saveTimer !== null) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saveTimer = null;
      invoke("save_vault", { payload: serializeVaultPayload() }).catch((error) => {
        console.error("Vault save failed", error);
      });
    }, SAVE_DEBOUNCE_MS);
  };

  const lockNow = async (message = "") => {
    detachIdleTimer();
    await flushPendingSave();
    try {
      await invoke("lock_vault");
    } catch (error) {
      console.error("lock_vault failed", error);
    }
    resetEphemeralVaultUiState();
    groups = [];
    items = [];
    hasHydrated = false;
    lockPassword = "";
    lockConfirmPassword = "";
    lockError = message;
    createMode = false;
    vaultStatus = "locked";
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
          items: cloneItems()
        });
        await invoke("create_vault", {
          masterPassword: lockPassword,
          initialPayload
        });
        const json = await invoke<string>("unlock_vault", { masterPassword: lockPassword });
        applyVaultPayload(json);
        finishUnlock();
      } catch (error) {
        lockError = typeof error === "string" ? error : "Could not create vault.";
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
        finishUnlock();
      } catch (error) {
        lockError = typeof error === "string" ? error : "Could not unlock vault.";
      } finally {
        lockBusy = false;
      }
    }
  };

  const finishUnlock = () => {
    lockPassword = "";
    lockConfirmPassword = "";
    lockError = "";
    vaultStatus = "unlocked";
    activeItemId = "";
    revealPassword = settings.revealSelectedPasswordsByDefault;
    generatorLength = settings.defaultGeneratorLength;
    generatedPassword = generatePasswordValue(generatorLength, generatorMode === "with-symbols");
    hasHydrated = true;
    lastActivityAt = Date.now();
    startIdleTimer();
  };

  const handleManualLock = () => {
    void lockNow("");
  };

  const beginRestore = async (event: Event) => {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    try {
      restoreFileContent = await file.text();
      restoreFileName = file.name;
      restoreError = "";
    } catch {
      restoreFileContent = "";
      restoreFileName = "";
      restoreError = "Could not read the selected file.";
    }
  };

  const cancelRestore = () => {
    restoreFileContent = "";
    restoreFileName = "";
    restorePassword = "";
    restoreError = "";
  };

  const handleRestoreSubmit = async () => {
    if (!restoreFileContent || !restorePassword || restoreBusy) return;
    restoreBusy = true;
    restoreError = "";
    try {
      const json = await invoke<string>("restore_backup", {
        masterPassword: restorePassword,
        backupJson: restoreFileContent
      });
      applyVaultPayload(json);
      restoreFileContent = "";
      restoreFileName = "";
      restorePassword = "";
      finishUnlock();
    } catch (error) {
      restoreError = typeof error === "string" ? error : "Restore failed.";
    } finally {
      restoreBusy = false;
    }
  };

  const copyText = async (value: string, kind: "generator" | "copy") => {
    try {
      if (!navigator.clipboard?.writeText) {
        throw new Error("Clipboard API unavailable.");
      }
      await navigator.clipboard.writeText(value);
      setFeedback(kind, "Copied to clipboard.");
      noteActivity();
    } catch {
      setFeedback(kind, "Clipboard access was blocked.");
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
      const payload = JSON.stringify({
        version: VAULT_PAYLOAD_VERSION,
        exportedAt: new Date().toISOString(),
        groups,
        items
      });
      const encrypted = await invoke<string>("export_backup", { payload });
      const blob = new Blob([encrypted], { type: "application/octet-stream" });
      const link = document.createElement("a");
      const stamp = new Date().toISOString().slice(0, 10);
      const safePrefix = settings.backupFilePrefix.trim() || "keeper-backup";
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

  const resetAllData = () => {
    if (!window.confirm("Reset Keeper to the starter demo data? This replaces your current vault contents.")) return;

    groups = cloneGroups();
    items = cloneItems();
    settings = cloneSettings();
    generatorLength = settings.defaultGeneratorLength;
    generatedPassword = generatePasswordValue(generatorLength, generatorMode === "with-symbols");
    resetEphemeralVaultUiState();
    sortKey = "created-desc";
    groupMode = "flat";
    setFeedback("backup", "Restored starter data.");
  };

  let resizeHandler: (() => void) | null = null;

  onMount(async () => {
    resizeHandler = () => updatePasswordTableOverflowHint();
    window.addEventListener("resize", resizeHandler);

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
      lockError = "Could not contact the secure vault. Restart Keeper.";
    }
  });

  onDestroy(() => {
    if (resizeHandler) {
      window.removeEventListener("resize", resizeHandler);
      resizeHandler = null;
    }
    detachIdleTimer();
    if (saveTimer !== null) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
  });

  $: if (hasHydrated && vaultStatus === "unlocked") {
    void (groups, items);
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
      groupName.includes(term)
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
  $: flaggedCount = items.filter((item) => item.status !== "ok").length;
  $: totalGroups = groups.length;
  $: activeGroupCount = groups.filter((group) => items.some((item) => item.groupId === group.id)).length;
  $: mainSearchResults = hasMainSearch
    ? items.filter((item) => {
        const term = mainSearchQuery.trim().toLowerCase();
        const groupName = getGroup(item.groupId)?.name.toLowerCase() ?? "";

        return (
          item.name.toLowerCase().includes(term) ||
          item.username.toLowerCase().includes(term) ||
          item.category.toLowerCase().includes(term) ||
          groupName.includes(term)
        );
      })
    : [];
  $: groupedItems = groups.map((group) => ({
    group,
    items: sortedItems.filter((item) => item.groupId === group.id)
  }));
  $: ungroupedItems = sortedItems.filter((item) => !item.groupId);
  $: generatedStrength = strengthFromPassword(generatedPassword);
  $: editorStrength = entryPassword ? strengthFromPassword(entryPassword) : 0;
  $: pendingDeletePassword = pendingPasswordDeleteId ? items.find((item) => item.id === pendingPasswordDeleteId) ?? null : null;
  $: pendingDeleteGroup = pendingGroupDeleteId ? groups.find((group) => group.id === pendingGroupDeleteId) ?? null : null;
  $: if (hasHydrated, section, groupMode, sortedItems.length, editorItemId, sidebarCollapsed) {
    tick().then(() => updatePasswordTableOverflowHint());
  }
</script>

{#if vaultStatus === "loading"}
  <div class="lock-screen">
    <div class="lock-card">
      <div class="brand-mark big">K</div>
      <h1 class="lock-title">Keeper</h1>
      <p class="lock-subtitle">Loading vault…</p>
    </div>
  </div>
{:else if vaultStatus !== "unlocked"}
  <div class="lock-screen">
    <div class="lock-card">
      <div class="brand-mark big">K</div>
      <h1 class="lock-title">Keeper</h1>
      <p class="lock-subtitle">
        {#if createMode}
          Create a master password to protect this vault. It is the only key that can decrypt your passwords — Keeper cannot recover it for you.
        {:else}
          Enter your master password to unlock.
        {/if}
      </p>

      <form class="lock-form" on:submit|preventDefault={handleUnlockSubmit}>
        <label class="field-stack">
          <span>Master password</span>
          <!-- svelte-ignore a11y-autofocus -->
          <input
            class="input"
            type="password"
            autocomplete={createMode ? "new-password" : "current-password"}
            bind:value={lockPassword}
            disabled={lockBusy}
            autofocus
          />
        </label>

        {#if createMode}
          <label class="field-stack">
            <span>Confirm password</span>
            <input
              class="input"
              type="password"
              autocomplete="new-password"
              bind:value={lockConfirmPassword}
              disabled={lockBusy}
            />
          </label>
          {#if lockPassword}
            <div class="feedback-card">
              <span class={`strength-pill ${statusFromStrength(strengthFromPassword(lockPassword))}`}>
                {strengthLabel(strengthFromPassword(lockPassword))}
              </span>
              <span>{strengthFromPassword(lockPassword)}% strength for your master password.</span>
            </div>
          {/if}
        {/if}

        {#if lockError}
          <p class="lock-error">{lockError}</p>
        {/if}

        <div class="button-row">
          <button class="primary-button" type="submit" disabled={lockBusy}>
            {#if lockBusy}
              {createMode ? "Creating vault…" : "Unlocking…"}
            {:else}
              {createMode ? "Create vault" : "Unlock"}
            {/if}
          </button>
        </div>
      </form>

      {#if !createMode}
        <details class="lock-restore">
          <summary>Restore from encrypted backup (.kpbak)</summary>
          <div class="lock-restore-body">
            <p class="lock-restore-hint">
              This replaces the current vault on this machine with the contents of the backup file.
            </p>
            <label class="field-stack">
              <span>Backup file</span>
              <input class="input" type="file" accept=".kpbak,application/json,application/octet-stream" on:change={beginRestore} />
            </label>
            {#if restoreFileName}
              <p class="feedback-line">Selected: {restoreFileName}</p>
              <label class="field-stack">
                <span>Master password for this backup</span>
                <input class="input" type="password" bind:value={restorePassword} disabled={restoreBusy} />
              </label>
              {#if restoreError}
                <p class="lock-error">{restoreError}</p>
              {/if}
              <div class="button-row">
                <button class="primary-button" type="button" on:click={handleRestoreSubmit} disabled={restoreBusy}>
                  {restoreBusy ? "Restoring…" : "Restore vault"}
                </button>
                <button class="secondary-button" type="button" on:click={cancelRestore} disabled={restoreBusy}>
                  Cancel
                </button>
              </div>
            {/if}
          </div>
        </details>
      {/if}
    </div>
  </div>
{:else}
<main class:sidebar-collapsed={sidebarCollapsed} class="shell">
  <aside class="sidebar">
    <div class="brand">
      <button class="sidebar-toggle" type="button" on:click={toggleSidebar} aria-label={sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}>
        <span class:collapsed={sidebarCollapsed} class="toggle-glyph">|||</span>
      </button>
      <div class="brand-mark">K</div>
      <div class="brand-copy">
        <div class="brand-name">Keeper</div>
        <div class="brand-subtitle">Private vault</div>
      </div>
    </div>

    <nav class="nav">
      <button type="button" class:active={section === "main"} on:click={() => setSection("main")}>
        <span class="nav-icon">M</span>
        <span>Main</span>
        <span class="badge">{items.length}</span>
      </button>
      <button type="button" class:active={section === "passwords"} on:click={() => setSection("passwords")}>
        <span class="nav-icon">P</span>
        <span>Passwords</span>
        <span class="badge">{items.length}</span>
      </button>
      <button type="button" class:active={section === "groups"} on:click={() => setSection("groups")}>
        <span class="nav-icon">G</span>
        <span>Groups</span>
        <span class="badge">{totalGroups}</span>
      </button>
      <button type="button" class:active={section === "settings"} on:click={() => setSection("settings")}>
        <span class="nav-icon">S</span>
        <span>Settings</span>
        <span class="badge">1</span>
      </button>
    </nav>

    <div class="sidebar-footer">
      <div class="profile-dot">F</div>
      <div class="footer-copy">
        <div class="footer-name">Frank</div>
        <div class="footer-note">{flaggedCount} items need review</div>
      </div>
      <button class="lock-button" type="button" on:click={handleManualLock} title="Lock vault">Lock</button>
    </div>
  </aside>

  <section class="workspace">
    {#if section === "settings"}
      <header class="workspace-header">
        <div>
          <p class="eyebrow">Keeper Vault</p>
          <h1>Settings</h1>
          <p class="header-copy">
            Control backup exports and the everyday behavior of Keeper on this machine.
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
        <section class="grid">
          <article class="panel">
            <div class="panel-header compact">
              <div>
                <p class="eyebrow">Search</p>
              </div>
            </div>

            <form class="search-form" on:submit|preventDefault={runMainSearch}>
              <label class="field-stack search-field">
                <span>Search by password name, username, category, or group</span>
                <div class="search-input-row">
                  <input class="input" placeholder="Search Keeper" bind:value={mainSearchInput} />
                  <button class="secondary-button" type="submit">Search</button>
                </div>
              </label>
            </form>

            {#if hasMainSearch}
              <div class="card-list top-gap">
                {#if mainSearchResults.length === 0}
                  <div class="empty-state">No passwords match this search.</div>
                {:else}
                  {#each mainSearchResults as item}
                    <article class="search-result-card" class:expanded={activeItemId === item.id}>
                      <button class="search-result-trigger" type="button" on:click={() => toggleSearchResult(item.id)}>
                        <div class="vault-card-top">
                          <div>
                            <div class="card-title">{item.name}</div>
                            <div class="card-subtitle">{item.username}</div>
                          </div>
                          <span class={`state-pill ${item.status}`}>{item.status}</span>
                        </div>
                        <div class="vault-card-bottom">
                          <span>{item.category}</span>
                          <span>{getGroup(item.groupId)?.name ?? "Ungrouped"}</span>
                        </div>
                      </button>

                      {#if activeItemId === item.id}
                        <div class="search-result-preview">
                          <div class="detail-card">
                            <div class="detail-row">
                              <span class="detail-label">Name</span>
                              <span>{item.name}</span>
                            </div>
                            <div class="detail-row">
                              <span class="detail-label">Username</span>
                              <span>{item.username}</span>
                            </div>
                            <div class="detail-row">
                              <span class="detail-label">Password</span>
                              <div class="detail-password">
                                <span>{revealPassword ? item.password : mask(item.password)}</span>
                                <div class="button-row compact">
                                  <button class="secondary-button small" type="button" on:click={() => (revealPassword = !revealPassword)}>
                                    {revealPassword ? "Hide" : "Reveal"}
                                  </button>
                                  <button class="secondary-button small" type="button" on:click={() => copyText(item.password, "copy")}>
                                    Copy
                                  </button>
                                </div>
                              </div>
                            </div>
                            <div class="detail-row">
                              <span class="detail-label">Group</span>
                              <span>{getGroup(item.groupId)?.name ?? "Ungrouped"}</span>
                            </div>
                            <div class="detail-row">
                              <span class="detail-label">Created</span>
                              <span>{formatDateTime(item.createdAt)}</span>
                            </div>
                            <div class="detail-row">
                              <span class="detail-label">Strength</span>
                              <div class="strength-row">
                                <div class="strength-track">
                                  <div class="strength-fill" style={`width:${item.strength}%`} />
                                </div>
                                <span>{item.strength}% {strengthLabel(item.strength)}</span>
                              </div>
                            </div>
                          </div>

                          <div class="button-row top-gap">
                            <button class="secondary-button" type="button" on:click={() => beginEditPassword(item)}>Edit</button>
                            <button class="danger-button" type="button" on:click={() => requestDeletePassword(item.id)}>Delete</button>
                          </div>

                          {#if copyFeedback}
                            <p class="feedback-line">{copyFeedback}</p>
                          {/if}
                        </div>
                      {/if}
                    </article>
                  {/each}
                {/if}
              </div>
            {/if}
          </article>
        </section>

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
              <input class="input" bind:value={entryPassword} placeholder="Paste or generate a password" />
            </label>

            {#if settings.showStrengthFeedback && entryPassword}
              <div class="feedback-card">
                <span class={`strength-pill ${statusFromStrength(editorStrength)}`}>{strengthLabel(editorStrength)}</span>
                <span>{editorStrength}% strength score for this password.</span>
              </div>
            {/if}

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
    {:else if section === "passwords"}
      <div class="passwords-layout">
        <section class="management-topbar">
          <div class="management-heading">
            <h2>Passwords</h2>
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
                <h3>{groupMode === "flat" ? "Table view" : "Grouped view"}</h3>
              </div>
              <span class="header-chip">{sortedItems.length} visible</span>
            </div>

            {#if groupMode === "flat"}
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
                        <td><div class="table-name">{item.name}</div></td>
                        <td>{item.username}</td>
                        <td>{item.category}</td>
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
                            <button class="secondary-button small" type="button" on:click={() => copyText(item.password, "copy")}>Copy</button>
                            <button class="danger-button small" type="button" on:click={() => requestDeletePassword(item.id)}>Delete</button>
                          </div>
                        </td>
                      </tr>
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
                                <input class="input" bind:value={entryPassword} placeholder="Paste or generate a password" />
                              </label>

                              {#if settings.showStrengthFeedback && entryPassword}
                                <div class="feedback-card">
                                  <span class={`strength-pill ${statusFromStrength(editorStrength)}`}>{strengthLabel(editorStrength)}</span>
                                  <span>{editorStrength}% strength score for this password.</span>
                                </div>
                              {/if}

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
                                <button class="secondary-button small" type="button" on:click={() => copyText(item.password, "copy")}>Copy</button>
                                <button class="danger-button small" type="button" on:click={() => requestDeletePassword(item.id)}>Delete</button>
                              </div>
                            </div>
                          </div>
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
                                <input class="input" bind:value={entryPassword} placeholder="Paste or generate a password" />
                              </label>

                              {#if settings.showStrengthFeedback && entryPassword}
                                <div class="feedback-card">
                                  <span class={`strength-pill ${statusFromStrength(editorStrength)}`}>{strengthLabel(editorStrength)}</span>
                                  <span>{editorStrength}% strength score for this password.</span>
                                </div>
                              {/if}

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
                              <button class="secondary-button small" type="button" on:click={() => copyText(item.password, "copy")}>Copy</button>
                              <button class="danger-button small" type="button" on:click={() => requestDeletePassword(item.id)}>Delete</button>
                            </div>
                          </div>
                        </div>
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
                              <input class="input" bind:value={entryPassword} placeholder="Paste or generate a password" />
                            </label>

                            {#if settings.showStrengthFeedback && entryPassword}
                              <div class="feedback-card">
                                <span class={`strength-pill ${statusFromStrength(editorStrength)}`}>{strengthLabel(editorStrength)}</span>
                                <span>{editorStrength}% strength score for this password.</span>
                              </div>
                            {/if}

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
            <h2>Groups</h2>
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
          <article class="panel">
            <div class="panel-header">
              <div>
                <p class="eyebrow">Backup</p>
                <h3>Export all vault data</h3>
              </div>
            </div>

            <p class="settings-copy">
              Export every password, every group, and your local settings into a readable JSON backup file.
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
                <strong>JSON</strong>
              </div>
            </div>

            <label class="field-stack top-gap">
              <span>Backup file prefix</span>
              <input class="input" bind:value={settings.backupFilePrefix} placeholder="keeper-backup" />
            </label>

            <div class="button-row top-gap">
              <button class="primary-button" type="button" on:click={exportBackup}>Export backup</button>
              <button class="danger-button" type="button" on:click={resetAllData}>Restore starter data</button>
            </div>

            {#if backupFeedback}
              <p class="feedback-line">{backupFeedback}</p>
            {/if}
          </article>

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
        </section>
      </div>
    {/if}
  </section>
</main>
{/if}

{#if pendingDeletePassword}
  <div class="confirm-overlay">
    <div aria-labelledby="delete-password-title" aria-modal="true" class="confirm-dialog" role="dialog">
      <p class="eyebrow">Confirm Delete</p>
      <h3 id="delete-password-title">Delete "{pendingDeletePassword.name}"?</h3>
      <p class="confirm-copy">
        This password entry will be permanently removed from Keeper. This action cannot be undone.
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
