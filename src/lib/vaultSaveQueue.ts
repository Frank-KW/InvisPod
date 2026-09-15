export type SavePhase = "saved" | "unsaved" | "saving" | "failed";

export type SaveState = {
  phase: SavePhase;
  error: string;
};

type VaultSaveQueueOptions = {
  getPayload: () => string;
  save: (payload: string) => Promise<void>;
  onState: (state: SaveState) => void;
  delayMs?: number;
};

const errorMessage = (error: unknown) =>
  typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : "InvisPod could not save the vault.";

export class VaultSaveQueue {
  private readonly getPayload: () => string;
  private readonly save: (payload: string) => Promise<void>;
  private readonly onState: (state: SaveState) => void;
  private readonly delayMs: number;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private drainPromise: Promise<void> | null = null;
  private queuedPayload: string | null = null;
  private savedPayload = "";

  constructor(options: VaultSaveQueueOptions) {
    this.getPayload = options.getPayload;
    this.save = options.save;
    this.onState = options.onState;
    this.delayMs = options.delayMs ?? 250;
  }

  markSaved(payload: string): void {
    this.savedPayload = payload;
    this.queuedPayload = null;
    this.publish("saved", "");
  }

  schedule(): void {
    const payload = this.getPayload();
    if (payload === this.savedPayload && this.drainPromise === null) {
      this.queuedPayload = null;
      this.clearTimer();
      this.publish("saved", "");
      return;
    }

    this.queuedPayload = payload;
    this.publish("unsaved", "");
    this.clearTimer();
    this.timer = setTimeout(() => {
      this.timer = null;
      void this.drain().catch(() => {
        // The failed state is published by drain and remains available for retry.
      });
    }, this.delayMs);
  }

  async flush(): Promise<void> {
    this.clearTimer();
    const current = this.getPayload();
    if (current !== this.savedPayload) {
      this.queuedPayload = current;
    }
    await this.drain();
  }

  dispose(): void {
    this.clearTimer();
  }

  private drain(): Promise<void> {
    if (this.drainPromise) return this.drainPromise;
    const operation = this.runDrain();
    this.drainPromise = operation;
    operation.then(
      () => {
        if (this.drainPromise === operation) this.drainPromise = null;
      },
      () => {
        if (this.drainPromise === operation) this.drainPromise = null;
      }
    );
    return operation;
  }

  private async runDrain(): Promise<void> {
    while (true) {
      const current = this.getPayload();
      const payload = this.queuedPayload ?? (current !== this.savedPayload ? current : null);
      if (payload === null || payload === this.savedPayload) {
        this.queuedPayload = null;
        this.publish("saved", "");
        return;
      }

      this.queuedPayload = null;
      this.publish("saving", "");
      const operation = this.save(payload);
      try {
        await operation;
        this.savedPayload = payload;
      } catch (error) {
        this.queuedPayload = this.getPayload();
        this.publish("failed", errorMessage(error));
        throw error;
      }

      const latest = this.getPayload();
      if (latest !== this.savedPayload) {
        this.queuedPayload = latest;
      }
    }
  }

  private clearTimer(): void {
    if (this.timer !== null) {
      clearTimeout(this.timer);
      this.timer = null;
    }
  }

  private publish(phase: SavePhase, error: string): void {
    this.onState({ phase, error });
  }
}
